use super::{person, Error, Session};
use crate::store::groups::{GroupRole, GroupState};
use crate::store::Store;

struct Fixture {
    dir: dyapp_test_support::TestDir,
    alice_device: dyapp_messaging::mls::Device,
    group_id: Vec<u8>,
    writes: Vec<crate::PreparedEnvelope>,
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
    let seal = [7; 32];
    let mut alice = open_session(&dir.path().join("alice.db"), &alice_id, &alice_device);
    let packages = vec![(
        crate::chat::device_mailbox(bob_device.certificate()).unwrap(),
        bob_device.key_package(false).unwrap(),
    )];
    let (group_id, writes) = alice
        .create_group("Team", "", &packages, &profiles, &seal)
        .unwrap();
    Fixture {
        dir,
        alice_device,
        group_id,
        writes,
        alice_id,
        bob_id,
        bob_device,
        profiles,
    }
}

fn open_session(
    path: &std::path::Path,
    identity: &dyapp_identity::Identity,
    device: &dyapp_messaging::mls::Device,
) -> Session {
    let mut store = Store::open(path, identity).unwrap();
    if store.sealed_device().unwrap().is_none() {
        store
            .stage_outbound(&device.seal(&[7; 32]).unwrap(), &[])
            .unwrap();
    }
    Session::open(store, &[7; 32]).unwrap()
}

#[test]
fn create_persists_the_owner_projection() {
    let fixture = setup();
    let store = Store::open(&fixture.dir.join("alice.db"), &fixture.alice_id).unwrap();
    let group = store.group(&fixture.group_id).unwrap().unwrap();
    assert_eq!(group.epoch, 2);
    assert_eq!(group.name, "Team");
    let members = store.group_members(&fixture.group_id).unwrap();
    assert_eq!(members.len(), 2);
    assert!(members.iter().any(|member| {
        member.peer_id == fixture.alice_id.peer_id() && member.role == GroupRole::Owner
    }));
    assert!(members.iter().any(|member| {
        member.peer_id == fixture.bob_id.peer_id() && member.role == GroupRole::Member
    }));
}

#[test]
fn join_persists_the_same_epoch_projection() {
    let fixture = setup();
    let mut bob = open_session(
        &fixture.dir.join("bob.db"),
        &fixture.bob_id,
        &fixture.bob_device,
    );
    let joined = bob
        .join_group(
            &fixture.writes[0].envelope().ciphertext,
            &fixture.writes[1].envelope().ciphertext,
            &fixture.profiles,
            &[7; 32],
        )
        .unwrap();
    assert_eq!(joined, fixture.group_id);
    let store = Store::open(&fixture.dir.join("bob.db"), &fixture.bob_id).unwrap();
    assert_eq!(store.group(&fixture.group_id).unwrap().unwrap().epoch, 2);
    assert_eq!(store.group_members(&fixture.group_id).unwrap().len(), 2);
    assert!(store
        .group_members(&fixture.group_id)
        .unwrap()
        .iter()
        .all(|member| member.state == GroupState::Member));
    let alice_store = Store::open(&fixture.dir.join("alice.db"), &fixture.alice_id).unwrap();
    assert_eq!(
        alice_store.group_events(&fixture.group_id).unwrap().len(),
        1
    );
    let events = store.group_events(&fixture.group_id).unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(
        events.first().map(|event| event.actor.as_str()),
        Some(fixture.alice_id.peer_id().as_str())
    );
}

fn add_charlie(
    fixture: &Fixture,
    charlie_device: &dyapp_messaging::mls::Device,
    profiles: &[dyapp_profile::VerifiedProfile],
) -> Vec<crate::PreparedEnvelope> {
    let mut alice = open_session(
        &fixture.dir.join("alice.db"),
        &fixture.alice_id,
        &fixture.alice_device,
    );
    alice
        .add_group_member(
            &fixture.group_id,
            &[(
                crate::chat::device_mailbox(charlie_device.certificate()).unwrap(),
                charlie_device.key_package(false).unwrap(),
            )],
            profiles,
            &[7; 32],
        )
        .unwrap()
}

fn joined_bob(fixture: &Fixture) -> Session {
    let mut bob = open_session(
        &fixture.dir.join("bob.db"),
        &fixture.bob_id,
        &fixture.bob_device,
    );
    bob.join_group(
        &fixture.writes.first().unwrap().envelope().ciphertext,
        &fixture.writes.get(1).unwrap().envelope().ciphertext,
        &fixture.profiles,
        &[7; 32],
    )
    .unwrap();
    bob
}

fn apply_group_writes(
    session: &mut Session,
    fixture: &Fixture,
    writes: &[crate::PreparedEnvelope],
    profiles: &[dyapp_profile::VerifiedProfile],
    transitions: &[(usize, u64)],
) {
    for &(index, epoch) in transitions {
        let ciphertext = &writes.get(index).unwrap().envelope().ciphertext;
        let protocol = dyapp_messaging::mls::epoch_of(ciphertext).unwrap();
        session
            .apply_group_commit(
                &fixture.group_id,
                ciphertext,
                profiles,
                &[7; 32],
            )
            .unwrap_or_else(|error| {
                panic!(
                    "group commit index {index}, projected epoch {epoch}, protocol {protocol:?}: {error:?}"
                )
            });
        let store = Store::open(&fixture.dir.join("bob.db"), &fixture.bob_id).unwrap();
        assert_eq!(
            store.group(&fixture.group_id).unwrap().unwrap().epoch,
            epoch
        );
    }
}

#[test]
fn owner_adds_and_the_new_member_joins_at_epoch_four() {
    let fixture = setup();
    let (charlie_id, charlie_device, charlie_profile) = person();
    let mut profiles = fixture.profiles.to_vec();
    profiles.push(charlie_profile);
    let mut alice = open_session(
        &fixture.dir.join("alice.db"),
        &fixture.alice_id,
        &fixture.alice_device,
    );
    let packages = vec![(
        crate::chat::device_mailbox(charlie_device.certificate()).unwrap(),
        charlie_device.key_package(false).unwrap(),
    )];
    let writes = alice
        .add_group_member(&fixture.group_id, &packages, &profiles, &[7; 32])
        .unwrap();
    assert_eq!(writes.len(), 4);
    let store = Store::open(&fixture.dir.join("alice.db"), &fixture.alice_id).unwrap();
    assert_eq!(store.group(&fixture.group_id).unwrap().unwrap().epoch, 4);
    assert_eq!(store.group_members(&fixture.group_id).unwrap().len(), 3);
    let events = store.group_events(&fixture.group_id).unwrap();
    assert_eq!(events.len(), 2);
    assert!(events.iter().any(|event| {
        event.kind == crate::store::groups::GROUP_EVENT_MEMBER_ADDED
            && event.actor == fixture.alice_id.peer_id()
            && event.target.as_deref() == Some(charlie_id.peer_id().as_str())
    }));

    let mut charlie = open_session(
        &fixture.dir.join("charlie.db"),
        &charlie_id,
        &charlie_device,
    );
    let joined = charlie
        .join_group(
            &writes.get(1).unwrap().envelope().ciphertext,
            &writes.get(3).unwrap().envelope().ciphertext,
            &profiles,
            &[7; 32],
        )
        .unwrap();
    assert_eq!(joined, fixture.group_id);
    let store = Store::open(&fixture.dir.join("charlie.db"), &charlie_id).unwrap();
    assert_eq!(store.group(&fixture.group_id).unwrap().unwrap().epoch, 4);
    assert_eq!(store.group_members(&fixture.group_id).unwrap().len(), 3);
}

fn assert_added_projection(
    store: &Store,
    group_id: &[u8],
    alice: &dyapp_identity::Identity,
    charlie: &dyapp_identity::Identity,
) {
    assert_eq!(store.group_members(group_id).unwrap().len(), 3);
    let events = store.group_events(group_id).unwrap();
    assert_eq!(events.len(), 2);
    assert!(events.iter().any(|event| {
        event.kind == crate::store::groups::GROUP_EVENT_MEMBER_ADDED
            && event.actor == alice.peer_id()
            && event.target.as_deref() == Some(charlie.peer_id().as_str())
    }));
}

#[test]
fn existing_member_applies_membership_then_metadata() {
    let fixture = setup();
    let (charlie_id, charlie_device, charlie_profile) = person();
    let mut profiles = fixture.profiles.to_vec();
    profiles.push(charlie_profile);
    let writes = add_charlie(&fixture, &charlie_device, &profiles);
    let mut bob = open_session(
        &fixture.dir.join("bob.db"),
        &fixture.bob_id,
        &fixture.bob_device,
    );
    bob.join_group(
        &fixture.writes.first().unwrap().envelope().ciphertext,
        &fixture.writes.get(1).unwrap().envelope().ciphertext,
        &fixture.profiles,
        &[7; 32],
    )
    .unwrap();
    apply_group_writes(&mut bob, &fixture, &writes, &profiles, &[(0, 2), (2, 4)]);
    let store = Store::open(&fixture.dir.join("bob.db"), &fixture.bob_id).unwrap();
    assert_added_projection(&store, &fixture.group_id, &fixture.alice_id, &charlie_id);
}

#[test]
fn owner_marks_a_removed_member_without_deleting_history() {
    let fixture = setup();
    let mut alice = open_session(
        &fixture.dir.join("alice.db"),
        &fixture.alice_id,
        &fixture.alice_device,
    );
    let writes = alice
        .remove_group_member(
            &fixture.group_id,
            &fixture.bob_id.peer_id(),
            &fixture.profiles,
            &[7; 32],
        )
        .unwrap();
    assert!(writes.is_empty());
    assert!(matches!(
        alice.remove_group_member(
            &fixture.group_id,
            &fixture.alice_id.peer_id(),
            &fixture.profiles,
            &[7; 32]
        ),
        Err(Error::UnauthorizedGroup)
    ));
    let store = Store::open(&fixture.dir.join("alice.db"), &fixture.alice_id).unwrap();
    assert_eq!(store.group(&fixture.group_id).unwrap().unwrap().epoch, 4);
    let members = store.group_members(&fixture.group_id).unwrap();
    assert!(members.iter().any(|member| {
        member.peer_id == fixture.bob_id.peer_id() && member.state == GroupState::Removed
    }));
    let events = store.group_events(&fixture.group_id).unwrap();
    assert_eq!(events.len(), 2);
    assert!(events.iter().any(|event| {
        event.kind == crate::store::groups::GROUP_EVENT_MEMBER_REMOVED
            && event.actor == fixture.alice_id.peer_id()
            && event.target.as_deref() == Some(fixture.bob_id.peer_id().as_str())
    }));
}

#[test]
fn owner_bans_and_blocks_readmission() {
    let fixture = setup();
    let mut alice = open_session(
        &fixture.dir.join("alice.db"),
        &fixture.alice_id,
        &fixture.alice_device,
    );
    let writes = alice
        .ban_group_member(
            &fixture.group_id,
            &fixture.bob_id.peer_id(),
            &fixture.profiles,
            &[7; 32],
        )
        .unwrap();
    assert!(writes.is_empty());
    let store = Store::open(&fixture.dir.join("alice.db"), &fixture.alice_id).unwrap();
    assert!(store
        .group_members(&fixture.group_id)
        .unwrap()
        .iter()
        .any(|member| member.peer_id == fixture.bob_id.peer_id()
            && member.state == GroupState::Banned));
    assert!(store
        .group_events(&fixture.group_id)
        .unwrap()
        .iter()
        .any(|event| {
            event.kind == crate::store::groups::GROUP_EVENT_MEMBER_BANNED
                && event.target.as_deref() == Some(fixture.bob_id.peer_id().as_str())
        }));
    assert!(matches!(
        alice.add_group_member(
            &fixture.group_id,
            &[(
                crate::chat::device_mailbox(fixture.bob_device.certificate()).unwrap(),
                fixture.bob_device.key_package(false).unwrap(),
            )],
            &fixture.profiles,
            &[7; 32]
        ),
        Err(Error::UnauthorizedGroup)
    ));
    assert_eq!(store.group(&fixture.group_id).unwrap().unwrap().epoch, 4);
    assert_eq!(store.group_events(&fixture.group_id).unwrap().len(), 2);
}

#[test]
fn existing_member_applies_a_ban() {
    let fixture = setup();
    let (charlie_id, charlie_device, charlie_profile) = person();
    let mut profiles = fixture.profiles.to_vec();
    profiles.push(charlie_profile);
    let additions = add_charlie(&fixture, &charlie_device, &profiles);
    let mut alice = open_session(
        &fixture.dir.join("alice.db"),
        &fixture.alice_id,
        &fixture.alice_device,
    );
    let writes = alice
        .ban_group_member(
            &fixture.group_id,
            &charlie_id.peer_id(),
            &profiles,
            &[7; 32],
        )
        .unwrap();
    let mut bob = joined_bob(&fixture);
    apply_group_writes(&mut bob, &fixture, &additions, &profiles, &[(0, 2), (2, 4)]);
    apply_group_writes(&mut bob, &fixture, &writes, &profiles, &[(0, 4), (1, 6)]);
    let store = Store::open(&fixture.dir.join("bob.db"), &fixture.bob_id).unwrap();
    assert!(
        store
            .group_members(&fixture.group_id)
            .unwrap()
            .iter()
            .any(|member| member.peer_id == charlie_id.peer_id()
                && member.state == GroupState::Banned)
    );
    assert!(store
        .group_events(&fixture.group_id)
        .unwrap()
        .iter()
        .any(|event| {
            event.kind == crate::store::groups::GROUP_EVENT_MEMBER_BANNED
                && event.target.as_deref() == Some(charlie_id.peer_id().as_str())
        }));
}

#[test]
fn existing_member_applies_a_removal() {
    let fixture = setup();
    let (charlie_id, charlie_device, charlie_profile) = person();
    let mut profiles = fixture.profiles.to_vec();
    profiles.push(charlie_profile);
    let additions = add_charlie(&fixture, &charlie_device, &profiles);
    let mut alice = open_session(
        &fixture.dir.join("alice.db"),
        &fixture.alice_id,
        &fixture.alice_device,
    );
    let writes = alice
        .remove_group_member(
            &fixture.group_id,
            &charlie_id.peer_id(),
            &profiles,
            &[7; 32],
        )
        .unwrap();
    assert_eq!(writes.len(), 2);
    let mut bob = joined_bob(&fixture);
    apply_group_writes(&mut bob, &fixture, &additions, &profiles, &[(0, 2), (2, 4)]);
    apply_group_writes(&mut bob, &fixture, &writes, &profiles, &[(0, 4), (1, 6)]);
    let store = Store::open(&fixture.dir.join("bob.db"), &fixture.bob_id).unwrap();
    assert!(store
        .group_members(&fixture.group_id)
        .unwrap()
        .iter()
        .any(
            |member| member.peer_id == charlie_id.peer_id() && member.state == GroupState::Removed
        ));
    assert!(store
        .group_events(&fixture.group_id)
        .unwrap()
        .iter()
        .any(|event| {
            event.kind == crate::store::groups::GROUP_EVENT_MEMBER_REMOVED
                && event.target.as_deref() == Some(charlie_id.peer_id().as_str())
        }));
}

#[test]
fn owner_changes_member_roles_and_rejects_replay() {
    let fixture = setup();
    let mut alice = open_session(
        &fixture.dir.join("alice.db"),
        &fixture.alice_id,
        &fixture.alice_device,
    );
    let promoted = alice
        .set_group_member_role(
            &fixture.group_id,
            &fixture.bob_id.peer_id(),
            GroupRole::Admin,
            &[7; 32],
        )
        .unwrap();
    assert_eq!(promoted.len(), 1);
    let mut bob = joined_bob(&fixture);
    apply_group_writes(&mut bob, &fixture, &promoted, &fixture.profiles, &[(0, 3)]);
    let member = bob
        .store()
        .group_member(&fixture.group_id, &fixture.bob_id.peer_id())
        .unwrap()
        .unwrap();
    assert_eq!(member.role, GroupRole::Admin);
    assert_eq!(member.since_epoch, 3);

    let demoted = alice
        .set_group_member_role(
            &fixture.group_id,
            &fixture.bob_id.peer_id(),
            GroupRole::Member,
            &[7; 32],
        )
        .unwrap();
    assert_eq!(demoted.len(), 1);
    apply_group_writes(&mut bob, &fixture, &demoted, &fixture.profiles, &[(0, 4)]);
    let store = Store::open(&fixture.dir.join("bob.db"), &fixture.bob_id).unwrap();
    let member = store
        .group_member(&fixture.group_id, &fixture.bob_id.peer_id())
        .unwrap()
        .unwrap();
    assert_eq!(member.role, GroupRole::Member);
    assert_eq!(member.since_epoch, 4);
    assert_eq!(store.group_events(&fixture.group_id).unwrap().len(), 1);
    assert!(bob
        .apply_group_commit(
            &fixture.group_id,
            &demoted.first().unwrap().envelope().ciphertext,
            &fixture.profiles,
            &[7; 32],
        )
        .is_err());
}

#[test]
fn ordinary_member_cannot_change_a_role() {
    let fixture = setup();
    let mut bob = open_session(
        &fixture.dir.join("bob.db"),
        &fixture.bob_id,
        &fixture.bob_device,
    );
    bob.join_group(
        &fixture.writes.first().unwrap().envelope().ciphertext,
        &fixture.writes.get(1).unwrap().envelope().ciphertext,
        &fixture.profiles,
        &[7; 32],
    )
    .unwrap();
    assert!(matches!(
        bob.set_group_member_role(
            &fixture.group_id,
            &fixture.bob_id.peer_id(),
            GroupRole::Admin,
            &[7; 32]
        ),
        Err(Error::UnauthorizedGroup)
    ));
}

#[test]
fn ordinary_member_cannot_add_another_identity() {
    let fixture = setup();
    let mut bob = open_session(
        &fixture.dir.join("bob.db"),
        &fixture.bob_id,
        &fixture.bob_device,
    );
    bob.join_group(
        &fixture.writes.first().unwrap().envelope().ciphertext,
        &fixture.writes.get(1).unwrap().envelope().ciphertext,
        &fixture.profiles,
        &[7; 32],
    )
    .unwrap();
    let (charlie_id, charlie_device, charlie_profile) = person();
    let mut profiles = fixture.profiles.to_vec();
    profiles.push(charlie_profile);
    let packages = vec![(
        crate::chat::device_mailbox(charlie_device.certificate()).unwrap(),
        charlie_device.key_package(false).unwrap(),
    )];
    assert!(matches!(
        bob.add_group_member(&fixture.group_id, &packages, &profiles, &[7; 32]),
        Err(Error::UnauthorizedGroup)
    ));
    assert!(matches!(
        bob.remove_group_member(
            &fixture.group_id,
            &fixture.alice_id.peer_id(),
            &fixture.profiles,
            &[7; 32]
        ),
        Err(Error::UnauthorizedGroup)
    ));
    let store = Store::open(&fixture.dir.join("bob.db"), &fixture.bob_id).unwrap();
    assert_eq!(store.group(&fixture.group_id).unwrap().unwrap().epoch, 2);
    assert_eq!(store.group_events(&fixture.group_id).unwrap().len(), 1);
    assert!(!store
        .group_members(&fixture.group_id)
        .unwrap()
        .iter()
        .any(|member| member.peer_id == charlie_id.peer_id()));
}

#[tokio::test]
async fn group_submission_keeps_partial_outbox_exact_after_reopen() {
    let fixture = setup();
    let expected = fixture
        .writes
        .iter()
        .map(|write| write.as_bytes().to_vec())
        .collect::<std::collections::BTreeSet<_>>();
    let mut alice = open_session(
        &fixture.dir.join("alice.db"),
        &fixture.alice_id,
        &fixture.alice_device,
    );
    assert!(alice
        .submit_group_writes(&mut [], fixture.writes.clone(), &[7; 32])
        .await
        .is_err());
    let store = Store::open(&fixture.dir.join("alice.db"), &fixture.alice_id).unwrap();
    let queued = store
        .due_outbound(i64::MAX)
        .unwrap()
        .into_iter()
        .map(|write| write.as_bytes().to_vec())
        .collect::<std::collections::BTreeSet<_>>();
    assert!(!queued.is_empty());
    assert!(queued.is_subset(&expected));
    drop(store);
    drop(alice);

    let mut reopened = open_session(
        &fixture.dir.join("alice.db"),
        &fixture.alice_id,
        &fixture.alice_device,
    );
    reopened.retry_due(&mut [], 0, &[7; 32]).await.unwrap();
    let store = Store::open(&fixture.dir.join("alice.db"), &fixture.alice_id).unwrap();
    let retried = store
        .due_outbound(i64::MAX)
        .unwrap()
        .into_iter()
        .map(|write| write.as_bytes().to_vec())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(retried, queued);
    assert_eq!(store.group_events(&fixture.group_id).unwrap().len(), 1);
}
