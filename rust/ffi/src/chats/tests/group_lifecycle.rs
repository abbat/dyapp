use super::favorites::Fixture;
use crate::{GroupCreation, GroupMemberInput, GroupRole, GroupState, GroupWrite};
use dyapp_client::session::Session;
use dyapp_client::store::Store;
use dyapp_identity::{Identity, SignedRecord};
use dyapp_messaging::mls::Device;
use dyapp_p2p_net::proto::Envelope;
use dyapp_profile::Profile;
use prost::Message as _;

fn install_session_device(fixture: &Fixture) -> (Device, GroupMemberInput) {
    let device = Device::new(
        &fixture.key.identity,
        fixture.device.identity.public_key(),
        1,
    )
    .unwrap();
    let member = member_input(&device);
    let mut store = Store::open(
        &std::path::Path::new(&fixture.dir).join("client.db"),
        &fixture.key.identity,
    )
    .unwrap();
    store
        .stage_outbound(&device.seal(&fixture.chats.seal_key).unwrap(), &[])
        .unwrap();
    let session = Session::open(store, &fixture.chats.seal_key).unwrap();
    *fixture.chats.session.lock().unwrap() = session;
    (device, member)
}

fn own_profile(fixture: &Fixture) -> Vec<u8> {
    let session = fixture.chats.session.lock().unwrap();
    Profile {
        version: 1,
        devices: vec![session.certificate().unwrap()],
        ..Default::default()
    }
    .sign(&fixture.key.identity)
    .encode_to_vec()
}

fn device_profile(identity: &Identity, device: &Device) -> Vec<u8> {
    Profile {
        version: 1,
        devices: vec![device.certificate().clone()],
        ..Default::default()
    }
    .sign(identity)
    .encode_to_vec()
}

fn member_input(device: &Device) -> GroupMemberInput {
    GroupMemberInput {
        mailbox: dyapp_client::mailbox(&device.device_key().unwrap().try_into().unwrap()).to_vec(),
        key_package: device.key_package(false).unwrap(),
    }
}

fn decode_record(bytes: &[u8]) -> Vec<u8> {
    let record = SignedRecord::decode(bytes).unwrap();
    Envelope::decode(record.payload.as_slice())
        .unwrap()
        .ciphertext
}

struct Joined {
    alice: Fixture,
    bob: Fixture,
    creation: GroupCreation,
    profiles: Vec<Vec<u8>>,
}

fn joined_group() -> Joined {
    let alice = Fixture::new();
    let bob = Fixture::new();
    let (bob_device, bob_member) = install_session_device(&bob);
    let profiles = vec![
        own_profile(&alice),
        device_profile(&bob.key.identity, &bob_device),
    ];
    let creation = alice
        .chats
        .create_group(
            "Team".into(),
            "Bounded group".into(),
            vec![bob_member],
            profiles.clone(),
        )
        .unwrap();
    assert_eq!(creation.group_id.len(), 16);
    assert_eq!(creation.writes.len(), 2);
    let joined = bob
        .chats
        .join_group(
            creation.writes.first().unwrap().ciphertext(),
            creation.writes.get(1).unwrap().ciphertext(),
            profiles.clone(),
        )
        .unwrap();
    assert_eq!(joined, creation.group_id);
    Joined {
        alice,
        bob,
        creation,
        profiles,
    }
}

#[test]
fn malformed_invite_link_fails_before_network() {
    let fixture = Fixture::new();
    assert!(fixture.chats.join_group_invite("invalid".into()).is_err());
}

#[test]
fn create_and_join_return_durable_opaque_writes() {
    let joined = joined_group();
    for write in &joined.creation.writes {
        assert_eq!(write.mailbox().len(), 32);
        assert_eq!(write.id().len(), 16);
    }
    assert_eq!(
        joined
            .bob
            .chats
            .group(joined.creation.group_id.clone())
            .unwrap()
            .unwrap()
            .epoch,
        2
    );
}

fn admin_commit(joined: &Joined) -> Vec<u8> {
    let writes = joined
        .alice
        .chats
        .session
        .lock()
        .unwrap()
        .set_group_member_role(
            &joined.creation.group_id,
            &joined.bob.key.peer_id(),
            dyapp_messaging::mls::GroupRole::Admin,
            &joined.alice.chats.seal_key,
        )
        .unwrap();
    decode_record(writes.first().unwrap().as_bytes())
}

#[test]
fn apply_commit_survives_reopen() {
    let joined = joined_group();
    joined
        .bob
        .chats
        .apply_group_commit(
            joined.creation.group_id.clone(),
            admin_commit(&joined),
            joined.profiles.clone(),
        )
        .unwrap();
    let members = joined
        .bob
        .chats
        .group_members(joined.creation.group_id.clone())
        .unwrap();
    assert_eq!(
        members
            .iter()
            .find(|member| member.peer_id == joined.bob.key.peer_id())
            .unwrap()
            .role,
        GroupRole::Admin
    );

    let bob = joined.bob.reopen();
    assert_eq!(
        bob.chats
            .group(joined.creation.group_id)
            .unwrap()
            .unwrap()
            .epoch,
        3
    );
}

fn apply_write(fixture: &Fixture, group_id: Vec<u8>, write: &GroupWrite, profiles: &[Vec<u8>]) {
    fixture
        .chats
        .apply_group_commit(group_id, write.ciphertext(), profiles.to_vec())
        .unwrap();
}

fn admin_with_charlie(joined: &Joined) -> (Vec<Vec<u8>>, Identity, Device) {
    let group_id = joined.creation.group_id.clone();
    let role_writes = joined
        .alice
        .chats
        .set_group_member_role(group_id.clone(), joined.bob.key.peer_id(), GroupRole::Admin)
        .unwrap();
    apply_write(
        &joined.bob,
        group_id.clone(),
        role_writes.first().unwrap(),
        &joined.profiles,
    );

    let charlie = Identity::try_generate().unwrap();
    let charlie_device =
        Device::new(&charlie, Identity::try_generate().unwrap().public_key(), 1).unwrap();
    let mut profiles = joined.profiles.clone();
    profiles.push(device_profile(&charlie, &charlie_device));
    let additions = joined
        .bob
        .chats
        .add_group_member(
            group_id.clone(),
            vec![member_input(&charlie_device)],
            profiles.clone(),
        )
        .unwrap();
    assert_eq!(additions.len(), 4);
    apply_write(
        &joined.alice,
        group_id.clone(),
        additions.first().unwrap(),
        &profiles,
    );
    apply_write(
        &joined.alice,
        group_id,
        additions.get(2).unwrap(),
        &profiles,
    );
    (profiles, charlie, charlie_device)
}

#[test]
fn admin_adds_member() {
    let joined = joined_group();
    admin_with_charlie(&joined);
    let group = joined
        .alice
        .chats
        .group(joined.creation.group_id.clone())
        .unwrap()
        .unwrap();
    assert_eq!(group.epoch, 4);
    assert_eq!(
        joined
            .alice
            .chats
            .group_members(group.group_id)
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn owner_removes_member() {
    let joined = joined_group();
    let (profiles, charlie, _) = admin_with_charlie(&joined);
    let group_id = joined.creation.group_id.clone();
    let removals = joined
        .alice
        .chats
        .remove_group_member(group_id.clone(), charlie.peer_id(), profiles.clone())
        .unwrap();
    assert_eq!(removals.len(), 2);
    apply_write(
        &joined.bob,
        group_id.clone(),
        removals.first().unwrap(),
        &profiles,
    );
    apply_write(
        &joined.bob,
        group_id.clone(),
        removals.get(1).unwrap(),
        &profiles,
    );
    let members = joined.bob.chats.group_members(group_id.clone()).unwrap();
    assert_eq!(
        members
            .iter()
            .find(|member| member.peer_id == charlie.peer_id())
            .unwrap()
            .state,
        GroupState::Removed
    );
    assert_eq!(joined.bob.chats.group(group_id).unwrap().unwrap().epoch, 6);
}

#[test]
fn owner_bans_and_admin_cannot_change_roles() {
    let joined = joined_group();
    let group_id = joined.creation.group_id.clone();
    let role_writes = joined
        .alice
        .chats
        .set_group_member_role(group_id.clone(), joined.bob.key.peer_id(), GroupRole::Admin)
        .unwrap();
    apply_write(
        &joined.bob,
        group_id.clone(),
        role_writes.first().unwrap(),
        &joined.profiles,
    );
    assert_eq!(
        joined
            .bob
            .chats
            .set_group_member_role(group_id.clone(), joined.bob.key.peer_id(), GroupRole::Admin,)
            .err()
            .unwrap()
            .to_string(),
        "group membership operation is not permitted"
    );
    let bans = joined
        .alice
        .chats
        .ban_group_member(
            group_id.clone(),
            joined.bob.key.peer_id(),
            joined.profiles.clone(),
        )
        .unwrap();
    assert_eq!(bans.len(), 0);
    let members = joined.alice.chats.group_members(group_id.clone()).unwrap();
    assert_eq!(
        members
            .iter()
            .find(|member| member.peer_id == joined.bob.key.peer_id())
            .unwrap()
            .state,
        GroupState::Banned
    );
    assert_eq!(
        joined.alice.chats.group(group_id).unwrap().unwrap().epoch,
        5
    );
}

#[test]
fn replayed_commit_is_rejected() {
    let joined = joined_group();
    let commit = admin_commit(&joined);
    joined
        .bob
        .chats
        .apply_group_commit(
            joined.creation.group_id.clone(),
            commit.clone(),
            joined.profiles.clone(),
        )
        .unwrap();
    assert!(joined
        .bob
        .chats
        .apply_group_commit(joined.creation.group_id, commit, joined.profiles)
        .is_err());
}

#[test]
fn invalid_group_inputs_fail_before_mutation() {
    let fixture = Fixture::new();
    let bob = Identity::try_generate().unwrap();
    let bob_device = Device::new(&bob, Identity::try_generate().unwrap().public_key(), 1).unwrap();
    let profiles = vec![own_profile(&fixture), device_profile(&bob, &bob_device)];
    let mut input = member_input(&bob_device);
    input.mailbox.clear();
    assert_eq!(
        fixture
            .chats
            .create_group(
                "Team".into(),
                String::new(),
                vec![input.clone()],
                profiles.clone(),
            )
            .err()
            .unwrap()
            .to_string(),
        "mailbox"
    );
    assert_eq!(fixture.chats.groups().unwrap(), Vec::new());
    assert!(fixture
        .chats
        .create_group(
            "Team".into(),
            String::new(),
            vec![member_input(&bob_device)],
            vec![vec![0]],
        )
        .is_err());
    assert_eq!(fixture.chats.groups().unwrap(), Vec::new());
    assert_eq!(
        fixture
            .chats
            .apply_group_commit(Vec::new(), Vec::new(), profiles)
            .unwrap_err()
            .to_string(),
        "groupId"
    );
}
