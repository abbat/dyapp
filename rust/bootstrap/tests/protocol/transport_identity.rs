use super::*;
use dyapp_messaging::mls::Device;

#[tokio::test]
async fn transport_rotation_preserves_signed_identity_and_device_certificate() {
    let address = start_config(|config| {
        config.roles = vec![Role::Store];
        config.limits.requests_per_second = 1000;
        config.limits.min_free_mb = 0;
    })
    .await;
    let identity = Identity::try_generate().unwrap();
    let device_key = Identity::try_generate().unwrap();
    let device = Device::new(&identity, device_key.public_key(), 1).unwrap();
    let profile = Profile {
        version: 1,
        devices: vec![device.certificate().clone()],
        ..Default::default()
    };
    let protocols = std::sync::Arc::new(dyapp_p2p_net::Protocols::public());

    let mut first = dyapp_client::Node::connect(address.clone(), protocols.clone())
        .await
        .unwrap();
    let first_transport = first.transport_peer_id();
    assert_ne!(first_transport.to_string(), identity.peer_id());
    assert_ne!(first_transport.to_string(), device_key.peer_id());
    first
        .publish_profile(profile.sign(&identity))
        .await
        .unwrap();
    drop(first);

    let mut second = dyapp_client::Node::connect(address, protocols)
        .await
        .unwrap();
    let second_transport = second.transport_peer_id();
    assert_ne!(second_transport, first_transport);
    assert_ne!(second_transport.to_string(), identity.peer_id());
    let verified = second.get_profile(&identity.peer_id()).await.unwrap();
    assert_eq!(verified.peer_id, identity.peer_id());
    assert!(verified.profile.devices.contains(device.certificate()));
    assert_eq!(
        device
            .certificate()
            .verify(Domain::DeviceCertificate)
            .unwrap(),
        identity.peer_id()
    );
}
