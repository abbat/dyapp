use super::*;
use crate::WrapError;
use dyapp_profile::Profile;

/// XOR with a fixed byte: stands in for the platform keystore.
struct TestStore;

impl KeyStore for TestStore {
    fn wrap(&self, secret: Vec<u8>) -> Result<Vec<u8>, WrapError> {
        Ok(secret.iter().map(|byte| byte ^ 0x5a).collect())
    }

    fn unwrap(&self, wrapped: Vec<u8>) -> Result<Vec<u8>, WrapError> {
        self.wrap(wrapped)
    }
}

fn device() -> (Arc<IdentityKey>, Arc<MlsDevice>) {
    let identity = IdentityKey::generate().unwrap();
    let device = MlsDevice::new(identity.clone(), IdentityKey::generate().unwrap(), 1).unwrap();
    (identity, device)
}

// The owner's signed profile listing `device`.
fn profile(owner: &IdentityKey, device: &MlsDevice) -> Vec<u8> {
    Profile {
        version: 1,
        devices: vec![device.device.certificate().clone()],
        ..Profile::default()
    }
    .sign(&owner.identity)
    .encode_to_vec()
}

#[test]
fn the_certificate_carries_the_public_device_key() {
    let device_key = IdentityKey::generate().unwrap();
    let device = MlsDevice::new(IdentityKey::generate().unwrap(), device_key.clone(), 1).unwrap();
    assert_eq!(
        device.device.device_key().unwrap(),
        device_key.identity.public_key().to_vec()
    );
}

#[test]
fn two_devices_exchange_messages_across_a_restart() {
    let (alice, alice_device) = device();
    let (bob, bob_device) = device();
    let profiles = vec![profile(&alice, &alice_device), profile(&bob, &bob_device)];
    let package = bob_device.key_package(false).unwrap();
    let created = alice_device
        .create_group(vec![package], profiles.clone())
        .unwrap();
    let bob_group = bob_device.join(created.welcome, profiles.clone()).unwrap();
    assert_eq!(bob_group.id().unwrap(), created.group.id().unwrap());

    let store: Arc<dyn KeyStore> = Arc::new(TestStore);
    let wrapped = bob_device.wrap_state_key(store.clone()).unwrap();
    let sealed = bob_device.seal().unwrap();
    let bob_device = MlsDevice::open(store.clone(), wrapped.clone(), sealed.clone()).unwrap();
    assert_eq!(bob_device.certificate(), profile_device(&profiles[1]));
    let bob_group = bob_device
        .load_group(created.group.id().unwrap())
        .unwrap()
        .unwrap();
    assert!(bob_device.load_group(b"none".to_vec()).unwrap().is_none());

    // Long enough that the ciphertext never holds it by chance; two bytes did in 0.2% of runs.
    let plaintext = b"a plaintext that must not leak!!".to_vec();
    let message = created
        .group
        .encrypt(alice_device.clone(), plaintext.clone())
        .unwrap();
    assert!(!message
        .windows(plaintext.len())
        .any(|w| w == plaintext.as_slice()));
    assert_eq!(
        bob_group
            .process(bob_device.clone(), message, profiles.clone())
            .unwrap(),
        MlsReceived::Message {
            sender: alice.peer_id(),
            plaintext
        }
    );
    let mut members = bob_group.members().unwrap();
    members.sort();
    let mut expected = vec![alice.peer_id(), bob.peer_id()];
    expected.sort();
    assert_eq!(members, expected);
    check_exported_secret(&bob_group, &bob_device, &created.group, &alice_device);
    assert!(bob_group
        .remove_revoked(bob_device, profiles.clone())
        .unwrap()
        .is_none());

    check_invalid_state(&created.group, alice_device, store, sealed);
}

// The certificate a one-device profile lists.
fn profile_device(record: &[u8]) -> Vec<u8> {
    let record = SignedRecord::decode(record).unwrap();
    Profile::decode(record.payload.as_slice()).unwrap().devices[0].encode_to_vec()
}

struct EpochFixture {
    alice: Arc<MlsDevice>,
    bob: Arc<MlsDevice>,
    carol: Arc<MlsDevice>,
    carol_identity: Arc<IdentityKey>,
    first: MlsNewGroup,
    second: MlsNewGroup,
    bob_first: Arc<MlsGroup>,
    bob_second: Arc<MlsGroup>,
    profiles: Vec<Vec<u8>>,
}

fn epoch_fixture() -> EpochFixture {
    let (alice, alice_device) = device();
    let (bob, bob_device) = device();
    let (carol, carol_device) = device();
    let profiles = vec![
        profile(&alice, &alice_device),
        profile(&bob, &bob_device),
        profile(&carol, &carol_device),
    ];
    let first = alice_device
        .create_group(
            vec![
                bob_device.key_package(false).unwrap(),
                carol_device.key_package(false).unwrap(),
            ],
            profiles.clone(),
        )
        .unwrap();
    let second = alice_device
        .create_group(
            vec![bob_device.key_package(false).unwrap()],
            profiles.clone(),
        )
        .unwrap();
    let bob_first = bob_device
        .join(first.welcome.clone(), profiles.clone())
        .unwrap();
    let bob_second = bob_device
        .join(second.welcome.clone(), profiles.clone())
        .unwrap();
    EpochFixture {
        alice: alice_device,
        bob: bob_device,
        carol: carol_device,
        carol_identity: carol,
        first,
        second,
        bob_first,
        bob_second,
        profiles,
    }
}

#[test]
fn groups_have_independent_epochs_topics_and_messages() {
    let fixture = epoch_fixture();
    assert_eq!(fixture.first.group.epoch().unwrap(), 1);
    assert_eq!(fixture.second.group.epoch().unwrap(), 1);
    assert_ne!(
        fixture.first.group.id().unwrap(),
        fixture.second.group.id().unwrap()
    );
    let first_topic = fixture
        .first
        .group
        .epoch_topic(fixture.alice.clone())
        .unwrap();
    let second_topic = fixture
        .second
        .group
        .epoch_topic(fixture.alice.clone())
        .unwrap();
    assert_eq!(first_topic.len(), 32);
    assert_ne!(first_topic, second_topic);
    assert_eq!(
        first_topic,
        fixture.bob_first.epoch_topic(fixture.bob.clone()).unwrap()
    );
    let message = fixture
        .first
        .group
        .encrypt(fixture.alice.clone(), b"first group".to_vec())
        .unwrap();
    assert!(fixture
        .bob_second
        .process(fixture.bob.clone(), message, fixture.profiles)
        .is_err());
}

struct Rotation {
    fixture: EpochFixture,
    old_topic: Vec<u8>,
    other_topic: Vec<u8>,
    stale: Vec<u8>,
    remaining: Vec<Vec<u8>>,
}

fn rotate_epoch() -> Rotation {
    let fixture = epoch_fixture();
    let old_topic = fixture
        .first
        .group
        .epoch_topic(fixture.alice.clone())
        .unwrap();
    let other_topic = fixture
        .second
        .group
        .epoch_topic(fixture.alice.clone())
        .unwrap();
    let stale = fixture
        .first
        .group
        .encrypt(fixture.alice.clone(), b"old epoch".to_vec())
        .unwrap();
    let mut remaining = fixture.profiles[..2].to_vec();
    remaining.push(
        Profile {
            version: 1,
            ..Profile::default()
        }
        .sign(&fixture.carol_identity.identity)
        .encode_to_vec(),
    );
    let commit = fixture
        .first
        .group
        .remove_revoked(fixture.alice.clone(), remaining.clone())
        .unwrap()
        .unwrap();
    assert_eq!(
        fixture
            .bob_first
            .process(fixture.bob.clone(), commit, remaining.clone())
            .unwrap(),
        MlsReceived::Commit
    );
    Rotation {
        fixture,
        old_topic,
        other_topic,
        stale,
        remaining,
    }
}

#[test]
fn a_commit_rotates_only_its_group_topic_and_rejects_stale_messages() {
    let Rotation {
        fixture,
        old_topic,
        other_topic,
        stale,
        remaining,
    } = rotate_epoch();
    assert_eq!(fixture.first.group.epoch().unwrap(), 2);
    assert_eq!(fixture.second.group.epoch().unwrap(), 1);
    assert_ne!(
        old_topic,
        fixture
            .first
            .group
            .epoch_topic(fixture.alice.clone())
            .unwrap()
    );
    assert_eq!(
        other_topic,
        fixture
            .second
            .group
            .epoch_topic(fixture.alice.clone())
            .unwrap()
    );
    assert_eq!(
        fixture
            .first
            .group
            .epoch_topic(fixture.alice.clone())
            .unwrap(),
        fixture.bob_first.epoch_topic(fixture.bob.clone()).unwrap()
    );
    assert!(fixture
        .bob_first
        .process(fixture.bob, stale, remaining)
        .is_err());
}

#[test]
fn adding_a_member_returns_personal_commit_and_welcome() {
    let fixture = epoch_fixture();
    let added = fixture
        .second
        .group
        .add(
            fixture.alice.clone(),
            vec![fixture.carol.key_package(false).unwrap()],
            fixture.profiles.clone(),
        )
        .unwrap();
    let carol_group = fixture
        .carol
        .join(added.welcome, fixture.profiles.clone())
        .unwrap();
    assert_eq!(
        fixture
            .bob_second
            .process(fixture.bob.clone(), added.commit, fixture.profiles.clone())
            .unwrap(),
        MlsReceived::Commit
    );
    assert_eq!(fixture.second.group.epoch().unwrap(), 2);
    assert_eq!(fixture.first.group.epoch().unwrap(), 1);
    assert_eq!(
        fixture.second.group.epoch_topic(fixture.alice).unwrap(),
        carol_group.epoch_topic(fixture.carol).unwrap()
    );
}

#[test]
fn received_debug_shows_no_text_or_sender() {
    let received = MlsReceived::Message {
        sender: "alice".into(),
        plaintext: b"secret".to_vec(),
    };
    assert_eq!(format!("{received:?}"), "Message { .. }");
}

fn check_exported_secret(
    bob_group: &MlsGroup,
    bob_device: &Arc<MlsDevice>,
    alice_group: &MlsGroup,
    alice_device: &Arc<MlsDevice>,
) {
    let secret = bob_group
        .export_secret(bob_device.clone(), "call".to_string(), vec![], 16)
        .unwrap();
    assert_eq!(secret.len(), 16);
    assert_eq!(
        secret,
        alice_group
            .export_secret(alice_device.clone(), "call".to_string(), vec![], 16)
            .unwrap()
    );
}

fn check_invalid_state(
    group: &MlsGroup,
    alice_device: Arc<MlsDevice>,
    store: Arc<dyn KeyStore>,
    sealed: Vec<u8>,
) {
    // A bad profile, a wrong-sized key and a different state key all fail.
    assert!(group
        .remove_revoked(alice_device, vec![vec![1, 2, 3]])
        .is_err());
    assert!(MlsDevice::open(store.clone(), vec![0; 31], sealed.clone()).is_err());
    let other = device().1.wrap_state_key(store.clone()).unwrap();
    assert!(MlsDevice::open(store, other, sealed).is_err());
}
