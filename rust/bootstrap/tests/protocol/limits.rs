use super::*;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::oneshot;

#[cfg(unix)]
#[path = "limits/sigterm.rs"]
mod sigterm;

pub(super) async fn while_node_runs<T>(
    running: &mut tokio::task::JoinHandle<()>,
    phase: &str,
    operation: impl std::future::Future<Output = T>,
) -> T {
    tokio::select! {
        result = running => panic!("opened node exited during {phase}: {result:?}"),
        result = tokio::time::timeout(Duration::from_secs(10), operation) =>
            result.unwrap_or_else(|_| panic!("opened node did not complete {phase}")),
    }
}

#[tokio::test]
async fn challenge_is_bound_to_its_connection() {
    let addr = start(100).await;
    let mut first = Client::connect(&addr).await;
    let mut second = Client::connect(&addr).await;
    let device = Identity::try_generate().unwrap();
    let nonce = first.challenge().await;
    second.challenge().await;
    let reply = second.mailbox(fetch(&device, nonce.clone())).await;
    assert_eq!(status(reply.status), Status::Denied);
    let reply = first.mailbox(fetch(&device, nonce)).await;
    assert_eq!(status(reply.status), Status::Ok);
}

#[tokio::test]
async fn bad_input_fails_only_its_request() {
    let addr = start(100).await;
    let profile = dyapp_p2p_net::PROFILE_PROTOCOL;
    // Not protobuf: field 1 with a length running past the end.
    assert_eq!(raw(&addr, profile.clone(), vec![0x0a, 0x7f, 1]).await, None);
    let oversized = vec![0; usize::try_from(MAX_CONTROL_MESSAGE_BYTES).unwrap() + 1];
    assert_eq!(
        raw(&addr, dyapp_p2p_net::MAILBOX_PROTOCOL, oversized).await,
        None
    );
    // Field 15 is a request variant from a newer client.
    let reply = raw(&addr, profile, vec![15 << 3 | 2, 0]).await.unwrap();
    let reply = proto::ProfileResponse::decode(reply.as_slice()).unwrap();
    assert_eq!(status(reply.status), Status::Unsupported);
    // An empty mailbox request decodes as no variant too.
    let reply = raw(&addr, dyapp_p2p_net::MAILBOX_PROTOCOL, vec![])
        .await
        .unwrap();
    let reply = proto::MailboxResponse::decode(reply.as_slice()).unwrap();
    assert_eq!(status(reply.status), Status::Unsupported);

    let mut client = Client::connect(&addr).await;
    assert_eq!(status(client.info().await.status), Status::Ok);
}

struct QuotaClock {
    start: Instant,
    wall: Duration,
    millis: Arc<AtomicU64>,
    // The last clock handle is released after the service's quota snapshots are written,
    // including when a blocking worker outlives the swarm task.
    _stopped: oneshot::Sender<()>,
}

impl dyapp_bootstrap::clock::Source for QuotaClock {
    fn instant(&self) -> Instant {
        self.start + self.elapsed()
    }

    fn unix(&self) -> Duration {
        self.wall + self.elapsed()
    }
}

impl QuotaClock {
    fn elapsed(&self) -> Duration {
        Duration::from_millis(self.millis.load(Relaxed))
    }
}

async fn quota_node(
    config: NodeConfig,
    key: Keypair,
    clock: QuotaClock,
) -> (Multiaddr, tokio::task::JoinHandle<()>) {
    let deadline = Duration::from_secs(10);
    let peer = key.public().to_peer_id();
    let store = BootstrapStore::new(config.storage.dir.to_str().unwrap()).unwrap();
    let clock = dyapp_bootstrap::clock::Clock::new(Arc::new(clock));
    let mut service = Service::with_clock(store, config, clock).unwrap();
    if service.config.roles.contains(&Role::Search) {
        let path = service.config.storage.search_path();
        let index = SearchIndex::open(&path, &service.config.search).unwrap();
        service.search = Some(Arc::new(index));
    }
    let mut swarm = Box::new(
        node::swarm_with_wire(
            key,
            &service.config.limits,
            &service.config.roles,
            service.wire.clone(),
        )
        .unwrap(),
    );
    swarm
        .listen_on("/ip4/127.0.0.1/tcp/0".parse().unwrap())
        .unwrap();
    let address = tokio::time::timeout(deadline, async {
        loop {
            if let SwarmEvent::NewListenAddr { address, .. } = swarm.select_next_some().await {
                break address.with(Protocol::P2p(peer));
            }
        }
    })
    .await
    .expect("quota node did not start listening");
    let running = tokio::spawn(Box::pin(node::run(*swarm, Arc::new(service))));
    (address, running)
}

async fn stop_quota_node(running: tokio::task::JoinHandle<()>, shutdown: oneshot::Receiver<()>) {
    running.abort();
    tokio::time::timeout(Duration::from_secs(10), async {
        assert!(running.await.unwrap_err().is_cancelled());
        shutdown
            .await
            .expect_err("shutdown is signaled by dropping the last clock handle");
    })
    .await
    .expect("quota node did not stop and release its snapshots");
}

async fn connect_quota_client(address: &Multiaddr, key: Keypair) -> Client {
    tokio::time::timeout(
        Duration::from_secs(10),
        Client::connect_with_key(address, key),
    )
    .await
    .expect("quota client did not connect")
}

#[tokio::test]
async fn request_limit_survives_node_restart_until_its_original_deadline() {
    let dir = protocol_build_path("quota-restart");
    let mut config = NodeConfig::default();
    config.storage.dir = dir.to_path_buf();
    config.network.id_pow_bits = 0;
    config.roles = vec![Role::Store];
    config.limits.requests_per_second = 2;
    let first_refill_ms = 1_000 / u64::from(config.limits.requests_per_second);

    let millis = Arc::new(AtomicU64::new(0));
    let wall = dyapp_bootstrap::clock::Clock::system().unix();
    let clock = |stopped| QuotaClock {
        start: Instant::now(),
        wall,
        millis: millis.clone(),
        _stopped: stopped,
    };
    let node_key = Keypair::generate_ed25519();
    let client_key = Keypair::generate_ed25519();
    let get = || {
        profile_request::Request::Get(proto::GetProfile {
            peer_id: vec![0; 32],
        })
    };

    let (stopped, shutdown) = tokio::sync::oneshot::channel();
    let (address, running) = quota_node(config.clone(), node_key.clone(), clock(stopped)).await;
    let mut client = connect_quota_client(&address, client_key.clone()).await;
    for _ in 0..config.limits.requests_per_second {
        assert_eq!(status(client.profile(get()).await.status), Status::NotFound);
    }
    assert_eq!(
        status(client.profile(get()).await.status),
        Status::RateLimited
    );
    assert_eq!(status(client.info().await.status), Status::Ok);

    drop(client);
    stop_quota_node(running, shutdown).await;

    millis.store(first_refill_ms - 1, Relaxed);
    let (stopped, shutdown) = tokio::sync::oneshot::channel();
    let (address, running) = quota_node(config, node_key, clock(stopped)).await;
    let mut client = connect_quota_client(&address, client_key).await;
    assert_eq!(
        status(client.profile(get()).await.status),
        Status::RateLimited
    );
    millis.store(first_refill_ms, Relaxed);
    assert_eq!(status(client.profile(get()).await.status), Status::NotFound);

    stop_quota_node(running, shutdown).await;
}

#[tokio::test]
async fn linked_device_publications_share_the_owner_search_window() {
    let dir = protocol_build_path("linked-search-quota");
    let mut config = NodeConfig::default();
    config.storage.dir = dir.to_path_buf();
    config.network.id_pow_bits = 0;
    config.roles = vec![Role::Store, Role::Search];
    config.search.min_profile_pow_bits = 2;

    let millis = Arc::new(AtomicU64::new(0));
    let (stopped, shutdown) = oneshot::channel();
    let clock = QuotaClock {
        start: Instant::now(),
        wall: Duration::from_hours(500_000),
        millis: millis.clone(),
        _stopped: stopped,
    };
    let (address, running) = quota_node(config, Keypair::generate_ed25519(), clock).await;
    let deadline = Duration::from_secs(10);
    let (mut first, mut second, profile) =
        Box::pin(linked_search_devices(&address, deadline)).await;
    tokio::time::timeout(
        deadline,
        first.node.search_publish(profile.sign(&first.identity)),
    )
    .await
    .expect("first publication did not complete")
    .unwrap();

    let update = Profile {
        version: 2,
        ..profile
    }
    .sign(&second.identity);
    let window = dyapp_bootstrap::search::UPDATE_SECONDS.unsigned_abs();
    millis.store((window - 1) * 1_000, Relaxed);
    let refused = tokio::time::timeout(deadline, second.node.search_publish(update.clone()))
        .await
        .expect("limited publication did not return");
    assert!(matches!(
        refused,
        Err(dyapp_client::Error::RateLimited(after)) if after == Duration::from_secs(1)
    ));
    millis.store(window * 1_000, Relaxed);
    tokio::time::timeout(deadline, second.node.search_publish(update))
        .await
        .expect("publication after refill did not complete")
        .unwrap();

    stop_quota_node(running, shutdown).await;
}

async fn linked_search_devices(
    address: &Multiaddr,
    deadline: Duration,
) -> (chat::Person, chat::Person, Profile) {
    let owner = Identity::try_generate().unwrap();
    let first = tokio::time::timeout(
        deadline,
        chat::Person::device(address, Identity::from_secret(&owner.secret()), 1),
    )
    .await
    .expect("first device did not connect");
    let second = tokio::time::timeout(deadline, chat::Person::device(address, owner, 2))
        .await
        .expect("second device did not connect");
    let mut devices = [
        (first.mailbox(), first.device.certificate().clone()),
        (second.mailbox(), second.device.certificate().clone()),
    ];
    devices.sort_by_key(|(mailbox, _)| *mailbox);
    let profile = Profile {
        version: 1,
        devices: devices
            .into_iter()
            .map(|(_, certificate)| certificate)
            .collect(),
        pow_bits: 2,
        pow_nonce: dyapp_profile::solve(&first.identity.public_key(), 2, 0, 100_000).unwrap(),
        ..Profile::default()
    };
    (first, second, profile)
}

#[tokio::test]
async fn connections_over_the_limit_are_refused() {
    let addr = start_with(|l| l.max_connections = 1).await;
    let mut first = Client::connect(&addr).await;
    let info = proto::NodeRequest {
        request: Some(node_request::Request::Info(proto::InfoRequest {})),
    };
    assert_eq!(
        raw(&addr, dyapp_p2p_net::NODE_PROTOCOL, info.encode_to_vec()).await,
        None
    );
    assert_eq!(status(first.info().await.status), Status::Ok);
}

#[tokio::test]
async fn connections_over_the_memory_limit_are_refused() {
    // The test process alone uses more than 1 MiB.
    let addr = start_with(|l| l.max_memory_mb = 1).await;
    let info = proto::NodeRequest {
        request: Some(node_request::Request::Info(proto::InfoRequest {})),
    };
    assert_eq!(
        raw(&addr, dyapp_p2p_net::NODE_PROTOCOL, info.encode_to_vec()).await,
        None
    );
}
