//! Search over the wire: spreading between nodes and busy nodes.
use super::*;

/// Starts a store and search node; `seed` joins it to an earlier one.
async fn start_search(seed: Option<&Multiaddr>) -> Multiaddr {
    let seed = seed.map(|addr| {
        let port = addr.iter().find_map(|p| match p {
            libp2p::multiaddr::Protocol::Tcp(port) => Some(port),
            _ => None,
        });
        format!("127.0.0.1:{}", port.unwrap())
    });
    start_config(|c| {
        c.roles = vec![Role::Store, Role::Search];
        c.seeds = seed.into_iter().collect();
        c.limits.requests_per_second = 1_000;
        c.limits.bytes_per_second = 1 << 20;
        c.search.min_profile_pow_bits = 2;
        c.search.min_heartbeat_pow_bits = 2;
    })
    .await
}

fn year_query(year: i64) -> proto::search_request::Request {
    proto::search_request::Request::Query(proto::SearchQuery {
        conditions: vec![proto::Condition {
            field: dyapp_p2p_net::search_results::BIRTH_AGE,
            op: proto::Op::Range.into(),
            ints: vec![year * 10_000, year * 10_000 + 1231],
            strings: vec![],
        }],
        limit: 0,
        ..Default::default()
    })
}

#[tokio::test]
async fn search_profile_spreads_between_nodes() {
    use proto::search_request::Request;
    dyapp_p2p_net::set_id_pow_bits(0);
    let a = start_search(None).await;
    let b = start_search(Some(&a)).await;
    let mut to_a = Client::connect(&a).await;
    let mut to_b = Client::connect(&b).await;
    let mut published = Vec::new();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    // Gossip only reaches B once the two nodes have exchanged subscriptions, so keep publishing.
    let hit = loop {
        assert!(
            tokio::time::Instant::now() < deadline,
            "no profile reached B"
        );
        let year = 2000 + i64::try_from(published.len()).unwrap();
        let identity = Identity::try_generate().unwrap();
        let pow_nonce = dyapp_profile::solve(&identity.public_key(), 2, 0, 100_000).unwrap();
        let record = Profile {
            version: 1,
            birth_year: Some(u32::try_from(year).unwrap()),
            pow_nonce,
            pow_bits: 2,
            ..Profile::default()
        }
        .sign(&identity);
        let r = to_a.search(Request::Publish(record.clone())).await;
        assert_eq!(status(r.status), Status::Ok);
        published.push(record);
        tokio::time::sleep(Duration::from_millis(500)).await;
        let r = to_b.search(year_query(year)).await;
        if let Some(hit) = r.hits.into_iter().next() {
            break hit;
        }
    };
    let get = Request::Get(proto::SearchGet {
        keys: vec![hit.key],
        puzzle: None,
    });
    let r = to_b.search(get).await;
    assert_eq!(r.records.len(), 1);
    assert!(published.contains(&r.records[0]));
}

#[tokio::test]
async fn digest_answers_256_bucket_hashes() {
    let addr = start_search(None).await;
    let mut client = Client::connect(&addr).await;
    for bucket in [None, Some(3)] {
        let request = proto::DigestRequest { topic: 0, bucket };
        client
            .swarm
            .behaviour_mut()
            .digest
            .send_request(&client.server, request);
        let reply = client
            .wait(|event| match event {
                BehaviourEvent::Digest(event) => response(event),
                _ => None,
            })
            .await;
        assert_eq!(status(reply.status), Status::Ok);
        // An empty index: every bucket hash is zero.
        assert_eq!(reply.hashes, vec![vec![0; 32]; 256]);
    }
}

#[tokio::test]
async fn search_queries_do_not_hold_up_the_node() {
    let addr = start_search(None).await;
    let mut client = Client::connect(&addr).await;
    for year in 2000..2008 {
        client.swarm.behaviour_mut().search.send_request(
            &client.server,
            proto::SearchRequest {
                request: Some(year_query(year)),
            },
        );
    }
    let info = proto::NodeRequest {
        request: Some(node_request::Request::Info(proto::InfoRequest {})),
    };
    client
        .swarm
        .behaviour_mut()
        .node
        .send_request(&client.server, info);
    let sent = tokio::time::Instant::now();
    let (mut answered, mut info_after) = (0, None);
    while answered < 8 || info_after.is_none() {
        let reply = client
            .wait(|event| match event {
                BehaviourEvent::Search(event) => response(event).map(Ok),
                BehaviourEvent::Node(event) => response(event).map(Err),
                _ => None,
            })
            .await;
        match reply {
            Ok(r) => {
                let busy = status(r.status) == Status::RateLimited && r.retry_after == 1;
                assert!(status(r.status) == Status::Ok || busy);
                answered += 1;
            }
            Err(_) => info_after = Some(sent.elapsed()),
        }
    }
    assert!(info_after.unwrap() < Duration::from_secs(1));
}

async fn assert_saturation_replies(client: &mut Client) {
    let sent = tokio::time::Instant::now();
    let (mut busy, mut info) = (false, false);
    while !busy || !info {
        match client
            .wait(|event| match event {
                BehaviourEvent::Search(event) => response(event).map(Ok),
                BehaviourEvent::Node(event) => response(event).map(Err),
                _ => None,
            })
            .await
        {
            Ok(reply) => {
                assert_eq!(status(reply.status), Status::RateLimited);
                assert_eq!(reply.retry_after, 1);
                busy = true;
            }
            Err(reply) => {
                assert_eq!(status(reply.status), Status::Ok);
                info = true;
            }
        }
    }
    assert!(sent.elapsed() < Duration::from_secs(1));
}

#[test]
fn search_worker_saturation_retries_without_stalling_info() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .max_blocking_threads(1)
        .build()
        .unwrap();
    runtime.block_on(async {
        let addr = start_search(None).await;
        let mut client = Client::connect(&addr).await;
        let (ready, started) = tokio::sync::oneshot::channel();
        let (release, held) = std::sync::mpsc::channel::<()>();
        let blocker = tokio::task::spawn_blocking(move || {
            let _ = ready.send(());
            // Dropping the sender also releases this worker during a failed assertion.
            let _ = held.recv();
        });
        started.await.unwrap();
        // Two queries take the workers, four wait in the group's queue and the last is refused.
        for year in 2000..2007 {
            client.swarm.behaviour_mut().search.send_request(
                &client.server,
                proto::SearchRequest {
                    request: Some(year_query(year)),
                },
            );
        }
        client.swarm.behaviour_mut().node.send_request(
            &client.server,
            proto::NodeRequest {
                request: Some(node_request::Request::Info(proto::InfoRequest {})),
            },
        );
        assert_saturation_replies(&mut client).await;
        drop(release);
        blocker.await.unwrap();
        // Each finished query starts the next queued one.
        for _ in 0..6 {
            let reply = client
                .wait(|event| match event {
                    BehaviourEvent::Search(event) => response(event),
                    _ => None,
                })
                .await;
            assert_eq!(status(reply.status), Status::Ok);
        }
    });
}

#[tokio::test]
async fn a_client_finds_a_lone_search_node() {
    dyapp_p2p_net::set_id_pow_bits(0);
    let a = start_search(None).await;
    let protocols = std::sync::Arc::new(dyapp_p2p_net::Protocols::public());
    let mut node = dyapp_client::Node::connect(a, protocols).await.unwrap();
    assert_eq!(node.providers(dyapp_p2p_net::SEARCH_KEY, 3).await.len(), 1);
}

#[tokio::test]
async fn named_search_without_a_confirmed_address() {
    check_named_search(false).await;
}

#[tokio::test]
async fn named_search_with_a_confirmed_address() {
    check_named_search(true).await;
}

async fn check_named_search(advertise: bool) {
    dyapp_p2p_net::set_id_pow_bits(0);
    let dir = dyapp_test_support::test_dir().unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let mut config = NodeConfig::default();
    config.network.name = "search-fixture".into();
    config.network.id_pow_bits = 0;
    config.roles = vec![Role::Store, Role::Search];
    config.listen = vec![format!("127.0.0.1:{port}")];
    if advertise {
        config.external.clone_from(&config.listen);
    }
    config.storage.dir = dir.path().to_path_buf();
    config.search.min_profile_pow_bits = 2;
    config.limits.min_free_mb = 0;
    config.resolve_secrets().unwrap();
    config.validate().unwrap();
    let peer = config.keygen(None).unwrap();
    let opened = node::open(config).await.unwrap();
    let running = tokio::spawn(opened.run());
    let outcome = tokio::time::timeout(
        Duration::from_secs(60),
        Box::pin(query_named_search(port, peer, advertise)),
    )
    .await;
    running.abort();
    assert!(running.await.unwrap_err().is_cancelled());
    outcome.expect("named search did not complete");
}

async fn query_named_search(port: u16, peer: PeerId, advertise: bool) {
    use dyapp_client::{profiles::Profiles, search, Node};
    let address = format!("/ip4/127.0.0.1/tcp/{port}/p2p/{peer}")
        .parse()
        .unwrap();
    let protocols = std::sync::Arc::new(dyapp_p2p_net::Protocols::new("search-fixture").unwrap());
    let mut entry = Node::connect(address, protocols.clone()).await.unwrap();
    let info = entry.info().await.unwrap();
    assert!(info.roles.contains(&(proto::Role::Search as i32)));
    assert_eq!(
        entry.providers(dyapp_p2p_net::SEARCH_KEY, 3).await.len(),
        usize::from(advertise),
        "only a node with a confirmed address is discoverable in this fixture"
    );
    let owner = Identity::try_generate().unwrap();
    let profile = Profile {
        version: 1,
        birth_year: Some(1990),
        pow_bits: 2,
        pow_nonce: dyapp_profile::solve(&owner.public_key(), 2, 0, 100_000).unwrap(),
        ..Profile::default()
    };
    let record = profile.sign(&owner);
    entry.publish_profile(record.clone()).await.unwrap();
    entry.search_publish(record).await.unwrap();
    let mut providers = search::connect_search_nodes(&mut entry, protocols, 3).await;
    assert!(!providers.offered.is_empty(), "{:?}", providers.failures);
    let cache = Profiles::default();
    let matches = search::search(&mut providers.nodes, &[], 0, 2, &cache, &[]).await;
    let [profile] = matches.profiles.as_slice() else {
        panic!(
            "expected exactly one verified profile: {:?}",
            matches.failures
        )
    };
    assert_eq!(profile.peer_id, owner.peer_id());
    let empty = search::search(
        &mut providers.nodes,
        &[nobody_condition()],
        0,
        2,
        &cache,
        &[],
    )
    .await;
    assert!(empty.profiles.is_empty(), "{:?}", empty.profiles);
    assert!(empty.failures.is_empty(), "{:?}", empty.failures);
}

fn nobody_condition() -> proto::Condition {
    proto::Condition {
        field: dyapp_p2p_net::search_results::BIRTH_AGE,
        op: proto::Op::Range.into(),
        ints: vec![990_000, 991_231],
        strings: vec![],
    }
}

#[tokio::test]
async fn a_client_finds_and_queries_search_nodes() {
    dyapp_p2p_net::set_id_pow_bits(0);
    let a = start_search(None).await;
    start_search(Some(&a)).await;
    let protocols = std::sync::Arc::new(dyapp_p2p_net::Protocols::public());
    let mut node = dyapp_client::Node::connect(a, protocols.clone())
        .await
        .unwrap();
    // B announces itself once it has joined A, so look again until both are found.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    let found = loop {
        let found = node.providers(dyapp_p2p_net::SEARCH_KEY, 3).await;
        if found.len() == 2 || tokio::time::Instant::now() > deadline {
            break found;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    };
    assert_eq!(found.len(), 2, "search nodes found: {found:?}");
    assert_eq!(node.providers(dyapp_p2p_net::SEARCH_KEY, 1).await.len(), 1);

    let mut peers = std::collections::HashSet::new();
    for address in found {
        let mut search = dyapp_client::Node::connect(address, protocols.clone())
            .await
            .unwrap();
        peers.insert(search.peer());
        let nobody = nobody_condition();
        let response = search.search_query(vec![nobody], 0).await.unwrap();
        assert_eq!(response.hits, [] as [dyapp_p2p_net::proto::SearchHit; 0]);
    }
    assert!(peers.contains(&node.peer()));
    assert_eq!(peers.len(), 2);

    let mut reached = dyapp_client::search::connect_search_nodes(&mut node, protocols, 3).await;
    assert_eq!(reached.nodes.len(), 2);
    assert!(reached.failures.is_empty(), "{:?}", reached.failures);
    let mut fields = dyapp_bootstrap::search::SEARCH_FIELDS.to_vec();
    fields.sort_unstable();
    assert_eq!(reached.offered, fields);
    let nobody = nobody_condition();
    let results = dyapp_client::search::search(
        &mut reached.nodes,
        &[nobody],
        0,
        0,
        &dyapp_client::profiles::Profiles::default(),
        &[],
    )
    .await;
    assert_eq!(results.profiles, [] as [dyapp_profile::VerifiedProfile; 0]);
    assert!(results.failures.is_empty(), "{:?}", results.failures);
}

// Profiles born in 1990 that `node` finds.
async fn hits(node: &mut dyapp_client::Node) -> usize {
    let year = proto::Condition {
        field: dyapp_p2p_net::search_results::BIRTH_AGE,
        op: proto::Op::Range.into(),
        ints: vec![19_900_000, 19_901_231],
        strings: vec![],
    };
    node.search_query(vec![year], 0).await.unwrap().hits.len()
}

#[tokio::test]
async fn search_tombstone_keeps_the_direct_profile() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    dyapp_p2p_net::set_id_pow_bits(0);
    let address = start_search(None).await;
    let protocols = std::sync::Arc::new(dyapp_p2p_net::Protocols::public());
    let mut node = dyapp_client::Node::connect(address.clone(), protocols.clone())
        .await
        .unwrap();
    let owner = Identity::try_generate().unwrap();
    let nonce = dyapp_profile::solve(&owner.public_key(), 2, 0, 100_000).unwrap();
    let profile = Profile {
        version: 1,
        birth_year: Some(1990),
        pow_nonce: nonce,
        pow_bits: 2,
        ..Profile::default()
    };
    let record = profile.sign(&owner);
    node.publish_profile(record.clone()).await.unwrap();
    node.search_publish(record).await.unwrap();
    assert_eq!(hits(&mut node).await, 1);

    let store =
        dyapp_client::store::Store::open(&test_dir.path().join("hide-replay.db"), &owner).unwrap();
    store.save_profile_draft(&profile).unwrap();
    store.hide_profile_draft(&owner, &profile).unwrap();
    let withdrawal = store.due_search_profile(u64::MAX).unwrap().unwrap();
    node.search_withdraw(withdrawal.clone()).await.unwrap();
    assert_eq!(hits(&mut node).await, 0);
    // A different transport peer replays only the captured record, without the owner's key.
    let mut attacker = dyapp_client::Node::connect(address, protocols)
        .await
        .unwrap();
    let replay = attacker.publish_profile(withdrawal).await;
    assert!(
        matches!(replay, Err(dyapp_client::Error::Status(Status::Denied))),
        "{replay:?}"
    );
    assert_eq!(
        node.get_profile(&owner.peer_id()).await.unwrap().profile,
        profile
    );
}

#[tokio::test]
async fn hiding_withdraws_the_profile_from_search_and_stops_heartbeats() {
    use dyapp_client::{publish, search};
    let test_dir = dyapp_test_support::test_dir().unwrap();
    dyapp_p2p_net::set_id_pow_bits(0);
    let a = start_search(None).await;
    // A lone node that never saw the tombstone, so it takes the unhidden version at once.
    let b = start_search(None).await;
    let protocols = std::sync::Arc::new(dyapp_p2p_net::Protocols::public());
    let connect = |address| dyapp_client::Node::connect(address, protocols.clone());
    let mut node = connect(a.clone()).await.unwrap();
    let mut nodes = vec![connect(a).await.unwrap()];
    let alice = Identity::try_generate().unwrap();
    let store = dyapp_client::store::Store::open(&test_dir.path().join("hide.db"), &alice).unwrap();
    let mut draft = Profile {
        birth_year: Some(1990),
        ..Profile::default()
    };
    assert!(publish::work(&mut draft, &alice.public_key(), 2, u64::MAX));
    let now = dyapp_bootstrap::clock::Clock::system()
        .timestamp()
        .unsigned_abs();
    let shown = publish::publish(&store, &mut node, &alice, &draft);
    let shown = shown.await.unwrap();
    assert!(search::publish_due(&store, &mut nodes, now).await.unwrap());
    assert_eq!(hits(&mut nodes[0]).await, 1);

    let hidden = publish::hide(&store, &alice, &shown).unwrap();
    // Within the 10 minutes, on the client and on the node.
    let due = search::publish_due(&store, &mut nodes, now + 1);
    assert!(due.await.unwrap());
    assert_eq!(hits(&mut nodes[0]).await, 0);
    let beat = search::beat_due(&store, &alice, hidden.version, 2, &mut nodes, now);
    assert!(!beat.await.unwrap());

    let again = publish::publish(&store, &mut node, &alice, &hidden);
    let again = again.await.unwrap();
    nodes.push(connect(b).await.unwrap());
    // The version after a tombstone waits out the window, then A still refuses it and B takes it.
    let early = search::publish_due(&store, &mut nodes, now + 600);
    assert!(!early.await.unwrap());
    let due = search::publish_due(&store, &mut nodes, now + 601);
    assert!(due.await.unwrap());
    assert_eq!(hits(&mut nodes[0]).await, 0);
    assert_eq!(hits(&mut nodes[1]).await, 1);
    let beat = search::beat_due(&store, &alice, again.version, 2, &mut nodes, now);
    assert!(beat.await.unwrap());

    // Identity removal with no search node reachable: the offline outcome, the tombstone held.
    let removed = publish::withdraw(&store, &mut node, &alice, &again);
    removed.await.unwrap();
    let offline = search::publish_due(&store, &mut [], now + 1202);
    assert!(!offline.await.unwrap());
    assert!(store.due_search_profile(now + 1202).unwrap().is_some());
}
