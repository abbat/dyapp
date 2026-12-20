use super::*;

#[test]
fn a_valid_received_deny_list_is_stored_and_counted() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let deny = DenyStore::open(&test_dir.path().join("deny.db")).unwrap();
    let keypair = Keypair::generate_ed25519();
    let peer = keypair.public().to_peer_id();
    let identity = crate::deny::signer(&keypair).unwrap();
    let entries = HashSet::from(["ab".repeat(32)]);
    let record = crate::deny::sign_at(&identity, &entries, 42);

    keep_deny_list(&deny, &peer, &record, 42);

    let stored = deny.received_at(42).unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].0, peer.to_string());
    assert_eq!(
        crate::deny::verify(&stored[0].2, &peer)
            .unwrap()
            .entries
            .len(),
        1
    );
}

#[tokio::test]
async fn a_listen_failure_does_not_prevent_a_local_listener() {
    let mut swarm = swarm(
        Keypair::generate_ed25519(),
        &Limits::default(),
        &[Role::Store],
    )
    .unwrap();

    open::listen(
        &mut swarm,
        &["192.0.2.7:33445".into(), "127.0.0.1:0".into()],
    )
    .unwrap();
}

#[tokio::test]
async fn an_unusable_cached_anchor_is_ignored_without_echoing_it() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let mut config = crate::NodeConfig::default();
    config.storage.dir = test_dir.path().to_path_buf();
    std::fs::write(config.storage.anchors_path(), "/ip4/127.0.0.1\n").unwrap();
    let mut swarm = swarm(
        Keypair::generate_ed25519(),
        &Limits::default(),
        &[Role::Store],
    )
    .unwrap();

    open::connect(&mut swarm, &config).unwrap();
}
