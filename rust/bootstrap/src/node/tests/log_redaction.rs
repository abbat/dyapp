use super::*;
use tracing::instrument::WithSubscriber as _;

#[tokio::test]
async fn node_run_reports_the_bound_listen_address() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let dir = test_dir.path().to_string_lossy();
    let mut config = crate::NodeConfig::default();
    config.storage.dir = test_dir.path().to_path_buf();
    let service =
        Arc::new(Service::new(crate::BootstrapStore::new(&dir).unwrap(), config).unwrap());
    let mut swarm = swarm(
        Keypair::generate_ed25519(),
        &service.config.limits,
        &service.config.roles,
    )
    .unwrap();
    swarm
        .listen_on("/ip4/127.0.0.1/tcp/0".parse().unwrap())
        .unwrap();

    let (ready, mut addresses) = tokio::sync::mpsc::unbounded_channel();
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_target(false)
        .with_writer(move || ListenReport(ready.clone()))
        .finish();
    let running = Box::pin(run(swarm, service).with_subscriber(subscriber));
    tokio::select! {
        address = tokio::time::timeout(std::time::Duration::from_secs(5), addresses.recv()) => {
            let address = address.expect("node did not report readiness").unwrap();
            let addr: Multiaddr = address.parse().unwrap();
            assert!(matches!(addr.iter().last(), Some(libp2p::multiaddr::Protocol::Tcp(port)) if port != 0));
        }
        () = running => panic!("node exited before reporting readiness"),
    }
}

struct ListenReport(tokio::sync::mpsc::UnboundedSender<String>);

impl std::io::Write for ListenReport {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        if let Ok(line) = std::str::from_utf8(data) {
            if let Some(address) = line.trim_end().split_once("listening address=") {
                let _ = self.0.send(address.1.to_owned());
            }
        }
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn log_subscriber(path: std::path::PathBuf) -> impl tracing::Subscriber {
    tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_target(false)
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(move || {
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .unwrap()
        })
        .finish()
}

fn capture(path: &Path, events: impl FnOnce()) -> String {
    tracing::subscriber::with_default(log_subscriber(path.to_path_buf()), events);
    std::fs::read_to_string(path).unwrap()
}

#[tokio::test]
async fn node_open_reports_startup_stages_in_order() {
    let dir = dyapp_test_support::test_dir().unwrap();
    let mut config = crate::NodeConfig::default();
    config.storage.dir = dir.path().to_path_buf();
    config.network.id_pow_bits = 0;
    config.roles = vec![Role::Store, Role::Search];
    config.listen = vec!["127.0.0.1:0".into()];
    config.resolve_secrets().unwrap();
    config.validate().unwrap();
    config.keygen(None).unwrap();

    let log_path = dir.path().join("startup.log");
    crate::node::open(config)
        .with_subscriber(log_subscriber(log_path.clone()))
        .await
        .expect("node startup");
    let log = std::fs::read_to_string(log_path).unwrap_or_default();
    let mut remaining = log.as_str();
    for stage in [
        "opening bootstrap stores",
        "initializing bootstrap network",
        "binding bootstrap listeners",
        "bootstrap service initialized",
    ] {
        remaining = remaining
            .split_once(stage)
            .unwrap_or_else(|| panic!("missing or out-of-order startup stage {stage}: {log}"))
            .1;
    }
}

fn foreign_peer_logs(address: &Multiaddr, peer: PeerId) {
    let mut foreign = crate::node::swarm(
        Keypair::generate_ed25519(),
        &Limits::default(),
        &[Role::Store],
    )
    .unwrap();
    identified::drop_foreign(&mut foreign, Some(address), peer, "foreign/1");
    identified::drop_foreign(&mut foreign, None, peer, "foreign/1");
}

fn assert_redacted(log: &str, canaries: &[&str]) {
    for canary in canaries {
        assert!(!log.contains(canary), "log leaked {canary}: {log}");
    }
}

#[tokio::test]
async fn tracing_events_redact_identifiers_addresses_and_sensitive_canaries() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let dir = test_dir.path().join("case-log-redaction");
    let mut config = crate::NodeConfig::default();
    config.storage.dir = dir.clone();
    let service = Service::new(
        crate::BootstrapStore::new(&dir.to_string_lossy()).unwrap(),
        config,
    )
    .unwrap();
    let peer = PeerId::random();
    let peer_text = peer.to_string();
    let address: Multiaddr = format!("/ip4/192.0.2.7/tcp/33445/p2p/{peer}")
        .parse()
        .unwrap();
    let request_peer = crate::service::Peer {
        id: peer_text.clone(),
        group: "192.0.2.0/24".into(),
        coarse: "192.0.0.0/16".into(),
    };
    let log = capture(&test_dir.path().join("redaction.log"), || {
        deny_lists::invalid_signature(&peer);
        run::events::external_addr(&address);
        foreign_peer_logs(&address, peer);
        for _ in 0..100 {
            service.strike(&request_peer);
        }
    });
    assert!(log.contains("deny list with a bad signature dropped"));
    assert!(log.contains("external address confirmed"));
    assert!(log.contains("peer banned"));
    let canaries = [
        peer_text.as_str(),
        "192.0.2.7",
        "192.0.2.0/24",
        "192.0.0.0/16",
        "test-secret-key",
        "test-token",
        "private message content",
    ];
    assert_redacted(&log, &canaries);
    let leaking = format!(
        "{peer_text} 192.0.2.7 192.0.2.0/24 192.0.0.0/16 \
         test-secret-key test-token private message content"
    );
    assert!(std::panic::catch_unwind(|| assert_redacted(&leaking, &canaries)).is_err());
}
