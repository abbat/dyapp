use super::{prepare, prepare_put, prepare_tokened_put, Error, Node, PreparedEnvelope};
use dyapp_identity::{Domain, Identity};
use dyapp_p2p_net::proto::{self, EnvelopeClass};
use dyapp_p2p_net::{build_configured_swarm, BehaviourEvent, Protocols, SwarmOptions};
use libp2p::futures::StreamExt;
use libp2p::identity::Keypair;
use libp2p::request_response::{Event as RequestEvent, Message as RequestMessage};
use libp2p::swarm::SwarmEvent;
use prost::Message as _;
use std::sync::{Arc, Mutex};

#[path = "group_topic_tests.rs"]
mod group_topic_tests;

#[test]
fn a_signal_over_the_node_limit_is_refused_not_truncated() {
    let signal = prepare(&[7; 32], vec![0; 900], EnvelopeClass::Signal, None).unwrap();
    assert_eq!(signal.envelope().class(), EnvelopeClass::Signal);
    assert!(matches!(
        prepare(&[7; 32], vec![0; 1024], EnvelopeClass::Signal, None),
        Err(Error::Input(_))
    ));
    prepare(&[7; 32], vec![0; 1024], EnvelopeClass::Message, None).unwrap();
}

#[test]
fn prepared_mailbox_write_reopens_with_exact_signed_bytes() {
    let mailbox = [7; 32];
    let prepared = prepare_put(&mailbox, vec![1, 2, 3]).unwrap();
    let bytes = prepared.as_bytes().to_vec();
    let reopened = PreparedEnvelope::from_bytes(bytes.clone()).unwrap();
    assert_eq!(reopened.as_bytes(), bytes);
    assert_eq!(reopened.mailbox(), &mailbox);
    assert_eq!(reopened.id(), prepared.id());
    let envelope = proto::Envelope::decode(reopened.record.payload.as_slice()).unwrap();
    assert_eq!(envelope.ciphertext, [1, 2, 3]);
    assert_eq!(envelope.class, EnvelopeClass::Message as i32);
    assert_ne!(
        prepare_put(&mailbox, vec![1, 2, 3]).unwrap().id(),
        prepared.id()
    );
    assert_eq!(
        format!("{prepared:?}"),
        format!("PreparedEnvelope {{ bytes_len: {}, .. }}", bytes.len())
    );
}

#[test]
fn a_tokened_write_carries_the_token_and_is_signed_by_its_key() {
    let token_key = dyapp_identity::Identity::try_generate().unwrap();
    let token = dyapp_identity::Identity::try_generate()
        .unwrap()
        .sign(dyapp_identity::Domain::WriteToken, vec![1])
        .encode_to_vec();
    let prepared = prepare_tokened_put(&[7; 32], vec![1], &token_key, &token).unwrap();
    assert_eq!(prepared.record.public_key, token_key.public_key());
    let envelope = proto::Envelope::decode(prepared.record.payload.as_slice()).unwrap();
    assert_eq!(envelope.write_token.unwrap().encode_to_vec(), token);
    assert!(proto::Envelope::decode(
        prepare_put(&[7; 32], vec![1])
            .unwrap()
            .record
            .payload
            .as_slice()
    )
    .unwrap()
    .write_token
    .is_none());
    assert!(matches!(
        prepare_tokened_put(&[7; 32], vec![1], &token_key, &[0xff]),
        Err(Error::Input(_))
    ));
}

#[test]
fn prepared_mailbox_write_rejects_wrong_address_and_tampering() {
    assert!(matches!(
        prepare_put(&[0; 31], vec![1]),
        Err(Error::Input(_))
    ));
    let prepared = prepare_put(&[0; 32], vec![1]).unwrap();
    let mut bytes = prepared.as_bytes().to_vec();
    *bytes.last_mut().unwrap() ^= 1;
    assert!(matches!(
        PreparedEnvelope::from_bytes(bytes),
        Err(Error::PreparedEnvelope)
    ));
}

fn spawn_mailbox_put_server(
    mut server: libp2p::Swarm<dyapp_p2p_net::Behaviour>,
    received: Arc<Mutex<Vec<dyapp_identity::SignedRecord>>>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        loop {
            let event = server.select_next_some().await;
            let SwarmEvent::Behaviour(BehaviourEvent::Mailbox(RequestEvent::Message {
                message:
                    RequestMessage::Request {
                        request, channel, ..
                    },
                ..
            })) = event
            else {
                continue;
            };
            let Some(proto::mailbox_request::Request::Put(record)) = request.request else {
                panic!("expected mailbox put");
            };
            received.lock().unwrap().push(record);
            server
                .behaviour_mut()
                .mailbox
                .send_response(
                    channel,
                    proto::MailboxResponse {
                        status: proto::Status::Ok.into(),
                        ..Default::default()
                    },
                )
                .unwrap();
        }
    })
}

#[tokio::test]
async fn node_put_and_prepared_retry_reach_the_mailbox() {
    let mut server =
        build_configured_swarm(Keypair::generate_ed25519(), SwarmOptions::default()).unwrap();
    server
        .listen_on("/ip4/127.0.0.1/tcp/0".parse().unwrap())
        .unwrap();
    let address = loop {
        if let SwarmEvent::NewListenAddr { address, .. } = server.select_next_some().await {
            break address;
        }
    };
    let received = Arc::new(Mutex::new(Vec::new()));
    let task = spawn_mailbox_put_server(server, Arc::clone(&received));
    let mut node = Node::connect(address, Arc::new(Protocols::public()))
        .await
        .unwrap();
    let mailbox = [7; 32];
    let prepared = prepare_put(&mailbox, vec![1]).unwrap();
    node.put_prepared(&prepared).await.unwrap();
    node.put_prepared(&prepared).await.unwrap();
    let fresh_id = node.put(&mailbox, vec![2]).await.unwrap();
    let records = received.lock().unwrap();
    assert_eq!(records.len(), 3);
    assert_eq!(records[0].encode_to_vec(), prepared.as_bytes());
    assert_eq!(records[1].encode_to_vec(), prepared.as_bytes());
    let fresh = proto::Envelope::decode(records[2].payload.as_slice()).unwrap();
    assert_eq!(fresh.id, fresh_id);
    assert_eq!(fresh.mailbox, mailbox);
    assert_eq!(fresh.ciphertext, [2]);
    // Other tests share the process counter, so only its presence and growth are certain here.
    assert!(
        crate::traffic().is_some_and(|[i, out]| i > 0 && out >= prepared.as_bytes().len() as u64)
    );
    task.abort();
}

fn mailbox_page_response(
    request: proto::MailboxRequest,
    challenges: &mut u8,
    seen: &Arc<Mutex<Vec<proto::Fetch>>>,
    first: &dyapp_identity::SignedRecord,
    second: &dyapp_identity::SignedRecord,
) -> proto::MailboxResponse {
    match request.request.unwrap() {
        proto::mailbox_request::Request::Challenge(_) => {
            *challenges += 1;
            proto::MailboxResponse {
                status: proto::Status::Ok.into(),
                nonce: vec![*challenges; 32],
                ..Default::default()
            }
        }
        proto::mailbox_request::Request::Fetch(record) => {
            record.verify(Domain::MailboxFetch).unwrap();
            let fetch = proto::Fetch::decode(record.payload.as_slice()).unwrap();
            assert_eq!(fetch.nonce, vec![*challenges; 32]);
            seen.lock().unwrap().push(fetch.clone());
            let (envelopes, more, next_cursor) = match fetch.cursor.as_slice() {
                [] if fetch.limit == 2 => (vec![first.clone()], true, vec![1; 10]),
                [1, ..] => (vec![second.clone()], false, Vec::new()),
                [3, ..] => (Vec::new(), true, vec![3; 10]),
                [] | [2, ..] => (Vec::new(), true, Vec::new()),
                _ => panic!("unexpected cursor"),
            };
            proto::MailboxResponse {
                status: proto::Status::Ok.into(),
                envelopes,
                more,
                next_cursor,
                ..Default::default()
            }
        }
        _ => panic!("unexpected mailbox request"),
    }
}

fn spawn_mailbox_page_server(
    mut server: libp2p::Swarm<dyapp_p2p_net::Behaviour>,
    seen: Arc<Mutex<Vec<proto::Fetch>>>,
) -> tokio::task::JoinHandle<()> {
    let first = prepare_put(&[7; 32], vec![1]).unwrap().record;
    let second = prepare_put(&[7; 32], vec![2]).unwrap().record;
    tokio::spawn(async move {
        let mut challenges = 0u8;
        loop {
            let event = server.select_next_some().await;
            let SwarmEvent::Behaviour(BehaviourEvent::Mailbox(RequestEvent::Message {
                message:
                    RequestMessage::Request {
                        request, channel, ..
                    },
                ..
            })) = event
            else {
                continue;
            };
            let response = mailbox_page_response(request, &mut challenges, &seen, &first, &second);
            server
                .behaviour_mut()
                .mailbox
                .send_response(channel, response)
                .unwrap();
        }
    })
}

async fn assert_invalid_pages(node: &mut Node, device: &Identity) {
    assert!(matches!(
        node.fetch_page(device, None, 0).await,
        Err(Error::Input(_))
    ));
    assert!(matches!(
        node.fetch_page(device, None, 101).await,
        Err(Error::Input(_))
    ));
    assert!(matches!(
        node.fetch_page(device, Some(&[]), 2).await,
        Err(Error::Input(_))
    ));
}

async fn assert_page_sequence(node: &mut Node, device: &Identity) {
    let first_page = node.fetch_page(device, None, 2).await.unwrap();
    assert_eq!(first_page.envelopes[0].ciphertext, [1]);
    assert!(first_page.more);
    assert_eq!(first_page.next_cursor.as_deref(), Some(&[1; 10][..]));
    let second_page = node
        .fetch_page(device, first_page.next_cursor.as_deref(), 2)
        .await
        .unwrap();
    assert_eq!(second_page.envelopes[0].ciphertext, [2]);
    assert!(!second_page.more);
    for cursor in [[2; 10], [3; 10]] {
        assert!(matches!(
            node.fetch_page(device, Some(&cursor), 2).await,
            Err(Error::Reply("mailbox cursor did not advance"))
        ));
    }
    // Existing callers still get the first-page result from an old node.
    let (envelopes, more) = node.fetch(device).await.unwrap();
    assert!(envelopes.is_empty() && more);
}

#[tokio::test]
async fn mailbox_pages_sign_fresh_challenges_and_reject_stalled_cursors() {
    let mut server =
        build_configured_swarm(Keypair::generate_ed25519(), SwarmOptions::default()).unwrap();
    server
        .listen_on("/ip4/127.0.0.1/tcp/0".parse().unwrap())
        .unwrap();
    let address = loop {
        if let SwarmEvent::NewListenAddr { address, .. } = server.select_next_some().await {
            break address;
        }
    };
    let seen = Arc::new(Mutex::new(Vec::new()));
    let task = spawn_mailbox_page_server(server, Arc::clone(&seen));
    let mut node = Node::connect(address, Arc::new(Protocols::public()))
        .await
        .unwrap();
    let device = Identity::try_generate().unwrap();
    assert_invalid_pages(&mut node, &device).await;
    assert_page_sequence(&mut node, &device).await;
    assert!(!task.is_finished());
    task.abort();
    let requests = seen.lock().unwrap();
    assert_eq!(requests.len(), 5);
    assert_eq!(requests[0].limit, 2);
    assert_eq!(requests[1].cursor, vec![1; 10]);
    assert_eq!(requests[4].limit, 0);
}

async fn provider_server() -> (libp2p::Multiaddr, tokio::task::JoinHandle<()>) {
    use libp2p::kad::{self, store::RecordStore};
    let mut server =
        build_configured_swarm(Keypair::generate_ed25519(), SwarmOptions::default()).unwrap();
    server
        .listen_on("/ip4/127.0.0.1/tcp/0".parse().unwrap())
        .unwrap();
    let address = loop {
        if let SwarmEvent::NewListenAddr { address, .. } = server.select_next_some().await {
            break address;
        }
    };
    // A confirmed address puts Auto-mode Kademlia in server mode, so it answers lookups.
    server.add_external_address(address.clone());
    let key = kad::RecordKey::new(&dyapp_p2p_net::SEARCH_KEY);
    server
        .behaviour_mut()
        .kad
        .start_providing(key.clone())
        .unwrap();
    // A second provider that refuses connections.
    let gone = kad::ProviderRecord::new(
        key,
        libp2p::PeerId::random(),
        vec!["/ip4/127.0.0.1/tcp/1".parse().unwrap()],
    );
    server
        .behaviour_mut()
        .kad
        .store_mut()
        .add_provider(gone)
        .unwrap();
    let task = tokio::spawn(async move {
        loop {
            server.select_next_some().await;
        }
    });
    (address, task)
}

#[tokio::test]
async fn providers_are_dialed_for_their_addresses() {
    dyapp_p2p_net::set_id_pow_bits(0);
    let (address, task) = Box::pin(provider_server()).await;
    let mut node = Node::connect(address.clone(), Arc::new(Protocols::public()))
        .await
        .unwrap();
    let address = address.with(libp2p::multiaddr::Protocol::P2p(node.peer()));

    // The refused dial ends the lookup well before the timeout.
    let started = std::time::Instant::now();
    assert_eq!(
        node.providers(dyapp_p2p_net::SEARCH_KEY, 3).await,
        std::slice::from_ref(&address)
    );
    assert_eq!(
        node.providers(dyapp_p2p_net::SEARCH_KEY, 1).await,
        [address]
    );
    assert_eq!(node.providers(dyapp_p2p_net::SEARCH_KEY, 0).await.len(), 0);
    assert_eq!(node.providers(dyapp_p2p_net::TURN_KEY, 3).await.len(), 0);
    assert!(started.elapsed() < super::TIMEOUT);
    // A node without the node-ID proof of work is not dialed.
    dyapp_p2p_net::set_id_pow_bits(200);
    assert_eq!(node.providers(dyapp_p2p_net::SEARCH_KEY, 3).await.len(), 0);
    task.abort();
}

fn search_kind(request: &proto::search_request::Request) -> &'static str {
    use proto::search_request::Request;
    match request {
        Request::Publish(_) => "publish",
        Request::Withdraw(_) => "withdraw",
        Request::Heartbeat(_) => "heartbeat",
        Request::Query(_) => "query",
        Request::Get(_) => "get",
    }
}

fn search_replies() -> std::vec::IntoIter<proto::SearchResponse> {
    use proto::{SearchResponse, Status};
    let reply = |status: Status| SearchResponse {
        status: status.into(),
        ..Default::default()
    };
    vec![
        SearchResponse {
            puzzle_challenge: vec![3; 16],
            puzzle_bits: 8,
            ..reply(Status::Puzzle)
        },
        SearchResponse {
            hits: vec![proto::SearchHit {
                key: vec![1; 32],
                version: 2,
            }],
            ..reply(Status::Ok)
        },
        SearchResponse {
            partial: true,
            ..reply(Status::Ok)
        },
        SearchResponse {
            retry_after: 30,
            ..reply(Status::RateLimited)
        },
        reply(Status::Denied),
        SearchResponse {
            puzzle_challenge: vec![3; 16],
            puzzle_bits: super::MAX_PUZZLE_BITS + 1,
            ..reply(Status::Puzzle)
        },
        SearchResponse {
            puzzle_challenge: vec![3; 15],
            puzzle_bits: super::MAX_PUZZLE_BITS,
            ..reply(Status::Puzzle)
        },
    ]
    .into_iter()
}

fn assert_fresh_nonces(nonces: &[u64], peer: &str) {
    assert_eq!(nonces.len(), 2);
    assert!(nonces[0] < nonces[1]);
    assert!(nonces
        .iter()
        .all(|nonce| dyapp_p2p_net::puzzle::solved(&[3; 16], peer, *nonce, 1)));
}

fn spawn_search_server(
    mut server: libp2p::Swarm<dyapp_p2p_net::Behaviour>,
    mut replies: std::vec::IntoIter<proto::SearchResponse>,
    received: Arc<Mutex<Vec<(libp2p::PeerId, proto::search_request::Request)>>>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        loop {
            let event = server.select_next_some().await;
            let SwarmEvent::Behaviour(BehaviourEvent::Search(RequestEvent::Message {
                peer,
                message:
                    RequestMessage::Request {
                        request, channel, ..
                    },
                ..
            })) = event
            else {
                continue;
            };
            received
                .lock()
                .unwrap()
                .push((peer, request.request.unwrap()));
            server
                .behaviour_mut()
                .search
                .send_response(channel, replies.next().unwrap())
                .unwrap();
        }
    })
}

async fn assert_search_exchanges(node: &mut Node) {
    let hits = node.search_query(Vec::new(), 7).await.unwrap().hits;
    assert_eq!(hits.len(), 1);
    assert!(node.search_get(vec![vec![1; 32]]).await.unwrap().partial);
    assert_search_busy_errors(node).await;
    assert_search_puzzle_errors(node).await;
}

async fn assert_search_busy_errors(node: &mut Node) {
    let record = Identity::try_generate()
        .unwrap()
        .sign(Domain::Profile, vec![]);
    assert!(matches!(
        node.search_publish(record.clone()).await,
        Err(Error::RateLimited(after)) if after.as_secs() == 30
    ));
    assert!(matches!(
        node.search_heartbeat(record).await,
        Err(Error::Status(proto::Status::Denied))
    ));
}

async fn assert_search_puzzle_errors(node: &mut Node) {
    assert!(matches!(
        node.search_get(Vec::new()).await,
        Err(Error::Reply("puzzle too hard"))
    ));
    assert!(matches!(
        node.search_query(Vec::new(), 0).await,
        Err(Error::Reply("bad puzzle challenge"))
    ));
}

fn assert_search_requests(received: &[(libp2p::PeerId, proto::search_request::Request)]) {
    use proto::search_request::Request;
    let kinds: Vec<_> = received
        .iter()
        .map(|(_, request)| search_kind(request))
        .collect();
    assert_eq!(
        kinds,
        [
            "query",
            "query",
            "get",
            "publish",
            "heartbeat",
            "get",
            "query"
        ]
    );
    let (peer, (Request::Query(first), Request::Query(solved), Request::Get(get))) = (
        received[0].0,
        (&received[0].1, &received[1].1, &received[2].1),
    ) else {
        panic!("unexpected requests {received:?}");
    };
    assert_eq!((first.limit, first.puzzle.as_ref()), (7, None));
    let puzzle = solved.puzzle.as_ref().unwrap();
    assert_eq!(puzzle.challenge, [3; 16]);
    assert!(dyapp_p2p_net::puzzle::solved(
        &puzzle.challenge,
        &peer.to_base58(),
        puzzle.nonce,
        8
    ));
    assert_eq!(get.keys, [vec![1; 32]]);
}

#[tokio::test]
async fn search_calls_solve_the_puzzle_and_surface_busy_nodes() {
    let options = SwarmOptions {
        search: true,
        ..SwarmOptions::default()
    };
    let mut server = build_configured_swarm(Keypair::generate_ed25519(), options).unwrap();
    server
        .listen_on("/ip4/127.0.0.1/tcp/0".parse().unwrap())
        .unwrap();
    let address = loop {
        if let SwarmEvent::NewListenAddr { address, .. } = server.select_next_some().await {
            break address;
        }
    };
    let received = Arc::new(Mutex::new(Vec::new()));
    let task = spawn_search_server(server, search_replies(), Arc::clone(&received));
    let mut node = Node::connect(address, Arc::new(Protocols::public()))
        .await
        .unwrap();
    assert_search_exchanges(&mut node).await;
    let received = received.lock().unwrap();
    assert_search_requests(&received);
    task.abort();
}

#[tokio::test]
async fn puzzle_nonces_are_fresh_and_a_repeated_refusal_stops_retrying() {
    let options = SwarmOptions {
        search: true,
        ..SwarmOptions::default()
    };
    let mut server = build_configured_swarm(Keypair::generate_ed25519(), options).unwrap();
    server
        .listen_on("/ip4/127.0.0.1/tcp/0".parse().unwrap())
        .unwrap();
    let address = loop {
        if let SwarmEvent::NewListenAddr { address, .. } = server.select_next_some().await {
            break address;
        }
    };
    let puzzle = proto::SearchResponse {
        status: proto::Status::Puzzle.into(),
        puzzle_challenge: vec![3; 16],
        puzzle_bits: 1,
        ..proto::SearchResponse::default()
    };
    let replies = vec![
        puzzle.clone(),
        proto::SearchResponse {
            status: proto::Status::Ok.into(),
            ..proto::SearchResponse::default()
        },
        puzzle.clone(),
        puzzle,
    ];
    let received = Arc::new(Mutex::new(Vec::new()));
    let task = spawn_search_server(server, replies.into_iter(), Arc::clone(&received));
    let mut node = Node::connect(address, Arc::new(Protocols::public()))
        .await
        .unwrap();
    node.search_query(Vec::new(), 0).await.unwrap();
    assert!(matches!(
        node.search_query(Vec::new(), 0).await,
        Err(Error::Reply("puzzle rejected"))
    ));
    let received = received.lock().unwrap();
    let nonces: Vec<_> = received
        .iter()
        .filter_map(|(_, request)| match request {
            proto::search_request::Request::Query(query) => {
                query.puzzle.as_ref().map(|puzzle| puzzle.nonce)
            }
            _ => None,
        })
        .collect();
    assert_fresh_nonces(&nonces, &node.swarm.local_peer_id().to_base58());
    task.abort();
}

#[tokio::test]
async fn cached_discovered_endpoint_reconnects_after_all_seeds_fail() {
    dyapp_p2p_net::set_id_pow_bits(0);
    let root = dyapp_test_support::test_dir().unwrap();
    let mut server =
        build_configured_swarm(Keypair::generate_ed25519(), SwarmOptions::default()).unwrap();
    let expected_peer = *server.local_peer_id();
    server
        .listen_on("/ip4/127.0.0.1/tcp/0".parse().unwrap())
        .unwrap();
    let address = loop {
        if let SwarmEvent::NewListenAddr { address, .. } = server.select_next_some().await {
            break address;
        }
    };
    let task = spawn_mailbox_put_server(server, Arc::new(Mutex::new(Vec::new())));
    let cache = crate::node_cache::Cache::at(root.path(), "");
    let mut initial =
        Node::connect_with_cache(address, Arc::new(Protocols::public()), cache, false)
            .await
            .unwrap();
    initial
        .put_prepared(&prepare_put(&[9; 32], vec![1]).unwrap())
        .await
        .unwrap();
    drop(initial);

    let network = dyapp_identity::network::Network {
        seeds: vec!["127.0.0.1:1".into()],
        name: String::new(),
    };
    let mut reconnected = crate::seed_connections::first_cached(&network, root.path())
        .await
        .unwrap();
    assert_eq!(reconnected.peer(), expected_peer);
    reconnected
        .put_prepared(&prepare_put(&[9; 32], vec![2]).unwrap())
        .await
        .unwrap();
    task.abort();
}

#[tokio::test]
async fn overlapping_slot_connections_attribute_mailbox_payloads() {
    dyapp_p2p_net::set_id_pow_bits(0);
    let first = dyapp_test_support::test_dir().unwrap();
    let second = dyapp_test_support::test_dir().unwrap();
    let mut server =
        build_configured_swarm(Keypair::generate_ed25519(), SwarmOptions::default()).unwrap();
    server
        .listen_on("/ip4/127.0.0.1/tcp/0".parse().unwrap())
        .unwrap();
    let address = tokio::time::timeout(super::TIMEOUT, async {
        loop {
            if let SwarmEvent::NewListenAddr { address, .. } = server.select_next_some().await {
                break address;
            }
        }
    })
    .await
    .expect("mailbox server did not start listening");
    let Some(libp2p::multiaddr::Protocol::Tcp(port)) = address.iter().last() else {
        panic!("expected a TCP listen address");
    };
    let task = spawn_mailbox_put_server(server, Arc::new(Mutex::new(Vec::new())));
    let network = dyapp_identity::network::Network {
        seeds: vec![format!("127.0.0.1:{port}")],
        name: String::new(),
    };
    let mut foreground = crate::seed_connections::first_for_slot(&network, first.path())
        .await
        .unwrap();
    let mut background = crate::seed_connections::first_for_slot(&network, first.path())
        .await
        .unwrap();
    let mut other = crate::seed_connections::first_for_slot(&network, second.path())
        .await
        .unwrap();
    assert_eq!(crate::slot_traffic(first.path()), None);
    assert_eq!(crate::slot_traffic(second.path()), None);

    let payload = prepare_put(&[9; 32], vec![1; 128]).unwrap();
    foreground.put_prepared(&payload).await.unwrap();
    let first_sample = crate::slot_traffic(first.path()).unwrap();
    assert!(first_sample[1] >= 128);
    assert_eq!(crate::slot_traffic(second.path()), None);

    other.put_prepared(&payload).await.unwrap();
    let second_sample = crate::slot_traffic(second.path()).unwrap();
    assert!(second_sample[1] >= 128);
    assert_eq!(crate::slot_traffic(first.path()), Some(first_sample));

    background.put_prepared(&payload).await.unwrap();
    assert!(crate::slot_traffic(first.path()).unwrap()[1] >= first_sample[1] + 128);
    assert_eq!(crate::slot_traffic(second.path()), Some(second_sample));
    task.abort();
}
