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
        crate::chat::device_mailbox(bob_device.certificate()).unwrap(),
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

fn open_alice(fixture: &Fixture) -> Session {
    let mut store = Store::open(&fixture.dir.join("alice.db"), &fixture.alice_id).unwrap();
    if store.sealed_device().unwrap().is_none() {
        store
            .stage_outbound(&fixture.alice_device.seal(&[7; 32]).unwrap(), &[])
            .unwrap();
    }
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
    let mut alice = open_alice(&fixture);
    let (charlie_id, charlie_device, charlie_profile) = person();
    let mut profiles = fixture.profiles.to_vec();
    profiles.push(charlie_profile);
    let invite = alice
        .create_group_invite(&fixture.group_id, None, Some(1), true, &[7; 32])
        .unwrap();
    let request = invite
        .join_request(
            &charlie_id.peer_id(),
            charlie_device.device_key().unwrap().try_into().unwrap(),
            [9; 16],
            &profiles,
        )
        .unwrap();
    let packages = [(
        crate::chat::device_mailbox(charlie_device.certificate()).unwrap(),
        charlie_device.key_package(false).unwrap(),
    )];
    for _ in 0..2 {
        alice
            .stage_group_join_request(&request.encode(), &profiles, &[7; 32])
            .unwrap()
            .unwrap();
    }
    drop(alice);
    let mut reopened = open_alice(&fixture);
    assert_eq!(reopened.pending_group_join_requests().unwrap().len(), 1);
    let writes = reopened
        .approve_group_join_request(&request, &packages, &profiles, &[7; 32])
        .unwrap();
    assert!(reopened.pending_group_join_requests().unwrap().is_empty());
    let store = Store::open(&fixture.dir.join("alice.db"), &fixture.alice_id).unwrap();
    let member = store
        .group_member(&fixture.group_id, &charlie_id.peer_id())
        .unwrap()
        .unwrap();
    assert_eq!(member.via_link, Some(invite.link_id));
    assert_eq!(member.source, GroupSource::JoinedThroughLink);
    assert!(reopened
        .approve_group_join_request(&request, &packages, &profiles, &[7; 32])
        .is_err());

    assert_joined(&fixture, &writes, &charlie_id, &charlie_device, &profiles);
}

fn assert_joined(
    fixture: &Fixture,
    writes: &[crate::PreparedEnvelope],
    charlie_id: &dyapp_identity::Identity,
    charlie_device: &dyapp_messaging::mls::Device,
    profiles: &[dyapp_profile::VerifiedProfile],
) {
    let mut store = Store::open(&fixture.dir.join("charlie.db"), charlie_id).unwrap();
    store
        .stage_outbound(&charlie_device.seal(&[7; 32]).unwrap(), &[])
        .unwrap();
    let mut charlie = Session::open(store, &[7; 32]).unwrap();
    charlie
        .join_group(
            &writes.get(1).unwrap().envelope().ciphertext,
            &writes.get(3).unwrap().envelope().ciphertext,
            profiles,
            &[7; 32],
        )
        .unwrap();
    let store = Store::open(&fixture.dir.join("charlie.db"), charlie_id).unwrap();
    assert_eq!(store.group(&fixture.group_id).unwrap().unwrap().epoch, 4);
}

#[test]
fn invalid_join_request_is_refused_without_pending() {
    let fixture = setup();
    let mut alice = open_alice(&fixture);
    let invite = alice
        .create_group_invite(&fixture.group_id, None, Some(1), true, &[7; 32])
        .unwrap();
    let mut tampered = request(&fixture, &invite);
    tampered.proof.first_mut().map(|byte| *byte ^= 1).unwrap();
    let event = alice
        .stage_group_join_request(&tampered.encode(), &fixture.profiles, &[7; 32])
        .unwrap()
        .unwrap();
    assert!(matches!(event, crate::chat::Event::Refused(_)));
    assert!(alice.pending_group_join_requests().unwrap().is_empty());
}

#[tokio::test]
async fn prepared_request_roundtrips_without_raw_secret() {
    let fixture = setup();
    let mut alice = open_alice(&fixture);
    let invite = alice
        .create_group_invite(&fixture.group_id, None, None, false, &[7; 32])
        .unwrap();
    let writes = alice
        .prepare_group_join_request(
            &invite,
            &fixture.bob_id.peer_id(),
            fixture.bob_device.device_key().unwrap().try_into().unwrap(),
            [4; 16],
            &fixture.profiles,
            &[7; 32],
        )
        .unwrap();
    assert_eq!(writes.len(), 1);
    let bytes = &writes.first().unwrap().envelope().ciphertext;
    assert!(bytes.windows(32).all(|window| window != invite.secret));
    let decoded = GroupJoinRequest::decode(bytes).unwrap();
    assert_eq!(decoded.requester, fixture.bob_id.peer_id());
    assert_eq!(decoded.group_id, fixture.group_id);
    assert_eq!(decoded.link_id, invite.link_id);
    alice
        .verify_group_join_request(&decoded, &fixture.profiles, &[7; 32])
        .unwrap();
    assert!(GroupJoinRequest::decode(bytes.get(..bytes.len() - 1).unwrap()).is_err());
    let envelope_id = *writes.first().unwrap().id();
    assert!(alice.send_staged(&mut [], writes, &[7; 32]).await.is_err());
    assert!(alice
        .store
        .due_outbound(i64::MAX)
        .unwrap()
        .iter()
        .any(|candidate| candidate.id() == &envelope_id));
}

#[test]
fn invite_request_verifies_capability_and_device() {
    let fixture = setup();
    let mut alice = open_alice(&fixture);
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
    let mut alice = open_alice(&fixture);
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
    member.source = GroupSource::JoinedThroughLink;
    member.via_link = Some(limited.link_id);
    member.since_epoch += 1;
    alice.store.save_group_member(&member).unwrap();
    assert!(alice
        .verify_group_join_request(&request(&fixture, &limited), &fixture.profiles, &[7; 32])
        .is_err());

    let banned = alice
        .create_group_invite(&fixture.group_id, None, None, false, &[7; 32])
        .unwrap();
    member.source = GroupSource::AddedByMember;
    member.via_link = None;
    member.state = GroupState::Banned;
    member.since_epoch += 1;
    alice.store.save_group_member(&member).unwrap();
    assert!(alice
        .verify_group_join_request(&request(&fixture, &banned), &fixture.profiles, &[7; 32])
        .is_err());
}

#[test]
fn invite_link_roundtrip_and_invalid_fields_fail() {
    let invite = GroupInvite {
        group_id: vec![7; 16],
        link_id: [8; 16],
        creator: "ab".repeat(32),
        secret: [9; 32],
        created_epoch: 4,
        expires_at_ms: Some(1_700_000_000_000),
        max_uses: Some(3),
        approval: true,
    };
    assert_eq!(
        GroupInvite::decode(&invite.encode()).unwrap().encode(),
        invite.encode()
    );
    assert!(GroupInvite::decode("dyapp/group-invite/v1?group=00").is_err());
    assert!(GroupInvite::decode(&format!("{}&approval=2", invite.encode())).is_err());
}
