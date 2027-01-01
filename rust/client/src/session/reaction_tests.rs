use super::*;
use crate::session::Submission;
use crate::store::messages::MessageKey;
use crate::store::{InboxKey, Store};
use dyapp_identity::Identity;
use dyapp_messaging::mls::Device;
use std::collections::BTreeSet;

struct Fixture {
    dir: dyapp_test_support::TestDir,
    alice_id: Identity,
    bob_id: Identity,
    group: Vec<u8>,
    profiles: Vec<dyapp_profile::VerifiedProfile>,
    alice: Session,
    alice2: Session,
    bob: Session,
}

fn person() -> (Identity, Device, dyapp_profile::VerifiedProfile) {
    let identity = Identity::try_generate().unwrap();
    let device = Device::new(&identity, Identity::try_generate().unwrap().public_key(), 1).unwrap();
    let profile = dyapp_profile::Profile {
        version: 1,
        devices: vec![device.certificate().clone()],
        ..Default::default()
    }
    .sign(&identity);
    (identity, device, dyapp_profile::verify(&profile).unwrap())
}

fn open(path: &std::path::Path, identity: &Identity, device: &Device) -> Session {
    let mut store = Store::open(path, identity).unwrap();
    store
        .stage_outbound(&device.seal(&[7; 32]).unwrap(), &[])
        .unwrap();
    Session::open(store, &[7; 32]).unwrap()
}

fn exchange_texts(
    alice: &mut Session,
    alice2: &mut Session,
    bob: &mut Session,
    group_id: &[u8],
    profiles: &[dyapp_profile::VerifiedProfile],
) {
    let writes = alice.stage_text(group_id, b"hello", &[7; 32]).unwrap().1;
    for session in [alice2, bob] {
        for write in &writes {
            session
                .stage_envelope(
                    &InboxKey {
                        mailbox: *write.mailbox(),
                        id: *write.id(),
                    },
                    &write.envelope().ciphertext,
                    profiles,
                    &[7; 32],
                )
                .unwrap();
        }
        let replies = session.stage_text(group_id, b"reply", &[7; 32]).unwrap().1;
        for write in replies {
            alice
                .stage_envelope(
                    &InboxKey {
                        mailbox: *write.mailbox(),
                        id: *write.id(),
                    },
                    &write.envelope().ciphertext,
                    profiles,
                    &[7; 32],
                )
                .unwrap();
        }
    }
}

fn include_device(profile: &mut dyapp_profile::VerifiedProfile, device: &Device) {
    profile.profile.devices.push(device.certificate().clone());
}

fn join_group(
    session: &mut Session,
    device: &Device,
    writes: &[crate::PreparedEnvelope],
    profiles: &[dyapp_profile::VerifiedProfile],
) {
    let mailbox = crate::chat::device_mailbox(device.certificate()).unwrap();
    let mut envelopes = writes
        .iter()
        .filter(|write| write.mailbox().as_slice() == mailbox.as_slice());
    let welcome = envelopes.next().unwrap();
    let metadata_commit = envelopes.next().unwrap();
    assert!(envelopes.next().is_none());
    session
        .join_group(
            &welcome.envelope().ciphertext,
            &metadata_commit.envelope().ciphertext,
            profiles,
            &[7; 32],
        )
        .unwrap();
}

fn fixture() -> Fixture {
    let dir = dyapp_test_support::test_dir().unwrap();
    let (alice_id, alice, mut alice_profile) = person();
    let (bob_id, bob_device, bob_profile) = person();
    let alice2_device =
        Device::new(&alice_id, Identity::try_generate().unwrap().public_key(), 2).unwrap();
    include_device(&mut alice_profile, &alice2_device);
    let profiles = vec![alice_profile, bob_profile];
    let packages = vec![
        (
            crate::chat::device_mailbox(alice2_device.certificate()).unwrap(),
            alice2_device.key_package(false).unwrap(),
        ),
        (
            crate::chat::device_mailbox(bob_device.certificate()).unwrap(),
            bob_device.key_package(false).unwrap(),
        ),
    ];
    let mut alice = open(&dir.path().join("alice.db"), &alice_id, &alice);
    let (group_id, writes) = alice
        .create_group("Team", "", &packages, &profiles, &[7; 32])
        .unwrap();
    let mut alice2 = open(&dir.path().join("alice2.db"), &alice_id, &alice2_device);
    let mut bob = open(&dir.path().join("bob.db"), &bob_id, &bob_device);
    for (session, device) in [(&mut alice2, &alice2_device), (&mut bob, &bob_device)] {
        join_group(session, device, &writes, &profiles);
    }
    exchange_texts(&mut alice, &mut alice2, &mut bob, &group_id, &profiles);
    Fixture {
        dir,
        alice_id,
        bob_id,
        group: group_id,
        profiles,
        alice,
        alice2,
        bob,
    }
}

fn react(
    session: &mut Session,
    group: &[u8],
    author: &str,
    target: [u8; 16],
    emoji: &str,
    removed: bool,
) -> Result<Vec<crate::PreparedEnvelope>, Error> {
    let key = MessageKey {
        group: group.to_vec(),
        author: author.to_owned(),
        id: target,
    };
    session
        .stage_reaction(&key, emoji, removed, &[7; 32])
        .map(|submission| submission.1)
}

fn deliver(
    session: &mut Session,
    profiles: &[dyapp_profile::VerifiedProfile],
    writes: &[crate::PreparedEnvelope],
) {
    for write in writes {
        session
            .stage_envelope(
                &InboxKey {
                    mailbox: *write.mailbox(),
                    id: *write.id(),
                },
                &write.envelope().ciphertext,
                profiles,
                &[7; 32],
            )
            .unwrap();
    }
}

fn reaction_target(session: &Session, group: &[u8]) -> [u8; 16] {
    session
        .store()
        .current_group_messages(group)
        .unwrap()
        .first()
        .unwrap()
        .0
        .key
        .id
}

#[tokio::test]
async fn reactions_converge_across_devices_and_offline_restart() {
    let mut f = fixture();
    let author = f.alice_id.peer_id();
    let target = reaction_target(&f.alice, &f.group);
    let own = react(&mut f.alice2, &f.group, &author, target, "👍", false).unwrap();
    deliver(&mut f.alice, &f.profiles, &own);
    let foreign = react(&mut f.bob, &f.group, &author, target, "😂", false).unwrap();
    deliver(&mut f.alice, &f.profiles, &foreign);
    let key = MessageKey {
        group: f.group.clone(),
        author: author.clone(),
        id: target,
    };
    let views = f
        .alice
        .store()
        .reactions_for_history(&key.group, &key.author, &[key.id])
        .unwrap();
    assert_eq!(views.len(), 2);
    assert!(views.iter().any(|view| view.mine));
    assert_eq!(f.alice.store().unread_reaction_count().unwrap(), 1);
    f.alice.mark_group_reactions_read(&f.group).unwrap();
    assert_eq!(f.alice.store().unread_reaction_count().unwrap(), 0);

    let removal = react(&mut f.bob, &f.group, &author, target, "😂", true).unwrap();
    deliver(&mut f.alice, &f.profiles, &removal);
    let views = f
        .alice
        .store()
        .reactions_for_history(&key.group, &key.author, &[key.id])
        .unwrap();
    assert_eq!(views.len(), 1);
    assert!(views.first().is_some_and(|view| view.mine));
}

#[tokio::test]
async fn queued_reaction_survives_offline_restart() {
    let mut f = fixture();
    let author = f.alice_id.peer_id();
    let target = reaction_target(&f.alice, &f.group);
    let key = MessageKey {
        group: f.group.clone(),
        author,
        id: target,
    };
    let queued = f
        .bob
        .submit_reaction(&mut [], &key, "🙏", false, &[7; 32])
        .await
        .unwrap();
    assert!(matches!(queued, Submission::Queued { .. }));
    let before = f
        .bob
        .store()
        .due_outbound(i64::MAX)
        .unwrap()
        .into_iter()
        .map(|write| write.as_bytes().to_vec())
        .collect::<BTreeSet<_>>();
    drop(f.bob);
    let reopened = Store::open(&f.dir.path().join("bob.db"), &f.bob_id).unwrap();
    let after = reopened
        .due_outbound(i64::MAX)
        .unwrap()
        .into_iter()
        .map(|write| write.as_bytes().to_vec())
        .collect::<BTreeSet<_>>();
    assert_eq!(before, after);
    let bob_session = Session::open(reopened, &[7; 32]).unwrap();
    let writes = bob_session.store().due_outbound(i64::MAX).unwrap();
    deliver(&mut f.alice2, &f.profiles, &writes);
    let views = f
        .alice2
        .store()
        .reactions_for_history(&key.group, &key.author, &[key.id])
        .unwrap();
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].emoji, "🙏");
    assert!(!views[0].mine);
}

#[test]
fn invalid_reaction_is_refused_before_staging() {
    let mut f = fixture();
    let author = f.alice_id.peer_id();
    let target = [2; 16];
    let before = f.bob.store().due_outbound(i64::MAX).unwrap().len();
    let key = MessageKey {
        group: f.group.clone(),
        author,
        id: target,
    };
    assert!(f.bob.stage_reaction(&key, "🚀", false, &[7; 32]).is_err());
    assert_eq!(f.bob.store().due_outbound(i64::MAX).unwrap().len(), before);
}
