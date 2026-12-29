use super::{person, Session};
use crate::session::groups::invites::{GroupInvite, GroupJoinRequest};
use crate::store::groups::{GroupSource, GroupState};
use crate::store::Store;

struct Fixture {
    dir: dyapp_test_support::TestDir,
    alice_device: dyapp_messaging::mls::Device,
    group_id: Vec<u8>,
    alice_id: dyapp_identity::Identity,
    bob_id: dyapp_identity::Identity,
    bob_device: dyapp_messaging::mls::Device,
    profiles: [dyapp_profile::VerifiedProfile; 2],
}

fn setup() -> Fixture {
    let dir = dyapp_test_support::test_dir().unwrap();
    let (alice_id, alice_device, alice_profile) = person();
    let (bob_id, bob_device, bob_profile) = person();
    let profiles = [alice_profile, bob_profile];
    let mut store = Store::open(&dir.path().join("alice.db"), &alice_id).unwrap();
    store
        .stage_outbound(&alice_device.seal(&[7; 32]).unwrap(), &[])
        .unwrap();
    let mut alice = Session::open(store, &[7; 32]).unwrap();
    let packages = vec![(
        bob_device.device_key().unwrap(),
        bob_device.key_package(false).unwrap(),
    )];
    let (group_id, _) = alice
        .create_group("Team", "", &packages, &profiles, &[7; 32])
        .unwrap();
    Fixture {
        dir,
        alice_device,
        group_id,
        alice_id,
        bob_id,
        bob_device,
        profiles,
    }
}

fn alice(fixture: &Fixture) -> Session {
    let mut store = Store::open(&fixture.dir.join("alice.db"), &fixture.alice_id).unwrap();
    store
        .stage_outbound(&fixture.alice_device.seal(&[7; 32]).unwrap(), &[])
        .unwrap();
    Session::open(store, &[7; 32]).unwrap()
}

fn request(fixture: &Fixture, invite: &GroupInvite) -> GroupJoinRequest {
    invite
        .join_request(
            &fixture.bob_id.peer_id(),
            fixture.bob_device.device_key().unwrap().try_into().unwrap(),
            [9; 16],
            &fixture.profiles,
        )
        .unwrap()
}

#[test]
fn approval_adds_link_member_once_and_joins() {
    let fixture = setup();
    let mut alice = alice(&fixture);
    let invite = alice
        .create_group_invite(&fixture.group_id, None, Some(1), true, &[7; 32])
        .unwrap();
    let request = request(&fixture, &invite);
    let packages = [(
        fixture.bob_device.device_key().unwrap(),
        fixture.bob_device.key_package(false).unwrap(),
    )];
    let writes = alice
        .approve_group_join_request(&request, &packages, &fixture.profiles, &[7; 32])
        .unwrap();
    assert_eq!(writes.len(), 6);
    let store = Store::open(&fixture.dir.join("alice.db"), &fixture.alice_id).unwrap();
    let member = store
        .group_member(&fixture.group_id, &fixture.bob_id.peer_id())
        .unwrap()
        .unwrap();
    assert_eq!(member.via_link, Some(invite.link_id));
    assert_eq!(member.source, GroupSource::JoinedThroughLink);
    assert!(alice
        .approve_group_join_request(&request, &packages, &fixture.profiles, &[7; 32])
        .is_err());

    let mut store = Store::open(&fixture.dir.join("bob.db"), &fixture.bob_id).unwrap();
    store
        .stage_outbound(&fixture.bob_device.seal(&[7; 32]).unwrap(), &[])
        .unwrap();
    let mut bob = Session::open(store, &[7; 32]).unwrap();
    bob.join_group(
        &writes.get(2).unwrap().envelope().ciphertext,
        &writes.get(5).unwrap().envelope().ciphertext,
        &fixture.profiles,
        &[7; 32],
    )
    .unwrap();
    let store = Store::open(&fixture.dir.join("bob.db"), &fixture.bob_id).unwrap();
    assert_eq!(store.group(&fixture.group_id).unwrap().unwrap().epoch, 3);
}

#[test]
fn invite_request_verifies_capability_and_device() {
    let fixture = setup();
    let mut alice = alice(&fixture);
    let invite = alice
        .create_group_invite(&fixture.group_id, None, Some(1), false, &[7; 32])
        .unwrap();
    let stored = alice.store.group_links(&fixture.group_id).unwrap();
    assert_eq!(stored.len(), 1);
    assert_ne!(stored.first().unwrap().sealed_secret, invite.secret);
    let join = request(&fixture, &invite);
    alice
        .verify_group_join_request(&join, &fixture.profiles, &[7; 32])
        .unwrap();
    let mut tampered = request(&fixture, &invite);
    tampered.proof.first_mut().map(|byte| *byte ^= 1).unwrap();
    assert!(alice
        .verify_group_join_request(&tampered, &fixture.profiles, &[7; 32])
        .is_err());
    assert!(invite
        .join_request(
            &fixture.bob_id.peer_id(),
            [0; 32],
            [8; 16],
            &fixture.profiles
        )
        .is_err());
}

#[test]
fn expired_revoked_over_limit_and_banned_requests_fail() {
    let fixture = setup();
    let mut alice = alice(&fixture);
    let expired = alice
        .create_group_invite(&fixture.group_id, Some(1), None, false, &[7; 32])
        .unwrap();
    assert!(alice
        .verify_group_join_request(&request(&fixture, &expired), &fixture.profiles, &[7; 32])
        .is_err());

    let revoked = alice
        .create_group_invite(&fixture.group_id, None, None, false, &[7; 32])
        .unwrap();
    assert!(alice
        .revoke_group_invite(&fixture.group_id, &revoked.link_id)
        .unwrap());
    assert!(alice
        .verify_group_join_request(&request(&fixture, &revoked), &fixture.profiles, &[7; 32])
        .is_err());

    let limited = alice
        .create_group_invite(&fixture.group_id, None, Some(1), false, &[7; 32])
        .unwrap();
    let mut member = alice
        .store
        .group_member(&fixture.group_id, &fixture.bob_id.peer_id())
        .unwrap()
        .unwrap();
    member.via_link = Some(limited.link_id);
    alice.store.save_group_member(&member).unwrap();
    assert!(alice
        .verify_group_join_request(&request(&fixture, &limited), &fixture.profiles, &[7; 32])
        .is_err());

    let banned = alice
        .create_group_invite(&fixture.group_id, None, None, false, &[7; 32])
        .unwrap();
    member.via_link = None;
    member.state = GroupState::Banned;
    alice.store.save_group_member(&member).unwrap();
    assert!(alice
        .verify_group_join_request(&request(&fixture, &banned), &fixture.profiles, &[7; 32])
        .is_err());
}
