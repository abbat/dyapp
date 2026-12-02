use super::*;

fn capture(path: &Path, events: impl FnOnce()) -> String {
    let writer_path = path.to_path_buf();
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_target(false)
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(move || {
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&writer_path)
                .unwrap()
        })
        .finish();
    tracing::subscriber::with_default(subscriber, events);
    std::fs::read_to_string(path).unwrap()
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
