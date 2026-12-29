use super::favorites::Fixture;
use crate::{GroupRole, GroupSource, GroupState};
use dyapp_identity::Identity;
use dyapp_messaging::mls::Device;
use dyapp_profile::Profile;
use prost::Message as _;

fn create_group(fixture: &Fixture, bob: &Identity, bob_device: &Device) -> Vec<u8> {
    let bob_profile = Profile {
        version: 1,
        devices: vec![bob_device.certificate().clone()],
        ..Default::default()
    }
    .sign(bob);
    let (group_id, writes) = {
        let mut session = fixture.chats.session.lock().unwrap();
        let own_profile = Profile {
            version: 1,
            devices: vec![session.certificate().unwrap()],
            ..Default::default()
        }
        .sign(&fixture.key.identity);
        let profiles =
            crate::mls::verified(&[own_profile.encode_to_vec(), bob_profile.encode_to_vec()])
                .unwrap();
        let mailbox =
            dyapp_client::mailbox(&bob_device.device_key().unwrap().try_into().unwrap()).to_vec();
        session
            .create_group(
                "Team",
                "Bounded group",
                &[(mailbox, bob_device.key_package(false).unwrap())],
                &profiles,
                &fixture.chats.seal_key,
            )
            .unwrap()
    };
    assert_eq!(writes.len(), 2);
    group_id
}

fn assert_group_members(fixture: &Fixture, bob: &Identity, group_id: Vec<u8>) {
    let members = fixture.chats.group_members(group_id).unwrap();
    assert_eq!(members.len(), 2);
    let owner = members
        .iter()
        .find(|member| member.peer_id == fixture.key.peer_id())
        .unwrap();
    assert_eq!(owner.role, GroupRole::Owner);
    assert_eq!(owner.state, GroupState::Member);
    assert_eq!(owner.source, GroupSource::AddedByMember);
    assert_eq!(owner.since_epoch, 1);
    let invited = members
        .iter()
        .find(|member| member.peer_id == bob.peer_id())
        .unwrap();
    assert_eq!(invited.role, GroupRole::Member);
    assert_eq!(invited.added_by, Some(fixture.key.peer_id()));
}

#[test]
fn typed_group_reads_preserve_projection() {
    let fixture = Fixture::new();
    let bob = Identity::try_generate().unwrap();
    let bob_device = Device::new(&bob, Identity::try_generate().unwrap().public_key(), 1).unwrap();
    let group_id = create_group(&fixture, &bob, &bob_device);

    let groups = fixture.chats.groups().unwrap();
    assert_eq!(groups.len(), 1);
    let view = groups.first().unwrap();
    assert_eq!(view.group_id, group_id);
    assert_eq!(view.state, GroupState::Member);
    assert_eq!(view.epoch, 2);
    assert_eq!(view.name, "Team");
    assert_eq!(view.description, "Bounded group");
    assert_eq!(
        view.permissions,
        dyapp_messaging::mls::GROUP_PERMISSIONS_MASK
    );
    assert!(!view.muted && !view.favorite);
    assert_eq!(
        fixture.chats.group(group_id.clone()).unwrap(),
        Some(view.clone())
    );
    assert_group_members(&fixture, &bob, group_id);
}

#[test]
fn group_reads_reject_invalid_ids_and_isolate_identities() {
    let fixture = Fixture::new();
    let bob = Identity::try_generate().unwrap();
    let bob_device = Device::new(&bob, Identity::try_generate().unwrap().public_key(), 1).unwrap();
    let group_id = create_group(&fixture, &bob, &bob_device);

    assert_eq!(
        fixture.chats.group(Vec::new()).unwrap_err().to_string(),
        "groupId"
    );
    assert_eq!(
        fixture
            .chats
            .group_members(vec![0; 31])
            .unwrap_err()
            .to_string(),
        "groupId"
    );
    let other = Fixture::new();
    assert_eq!(other.chats.group(group_id.clone()).unwrap(), None);
    assert_eq!(other.chats.groups().unwrap(), Vec::new());
    assert_eq!(other.chats.group_members(group_id).unwrap(), Vec::new());
}
