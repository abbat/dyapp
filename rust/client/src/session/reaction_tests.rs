use super::*;
use crate::store::messages::MessageKey;
use crate::store::{InboxKey, Store};
use dyapp_identity::Identity;
use dyapp_messaging::mls::Device;
use std::collections::BTreeSet;

struct Fixture {
    _dir: dyapp_test_support::TestDir,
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
    store.stage_outbound(&device.seal(&[7; 32]).unwrap(), &[]).unwrap();
    Session::open(store, &[7; 32]).unwrap()
}

fn fixture() -> Fixture {
    let dir = dyapp_test_support::test_dir().unwrap();
    let (alice_id, alice, mut alice_profile) = person();
    let (bob_id, bob, bob_profile) = person();
    let alice2_device = Device::new(&alice_id, Identity::try_generate().unwrap().public_key(), 2).unwrap();
    alice_profile.profile.devices.push(alice2_device.certificate().clone());
    let profiles = vec![alice_profile, bob_profile];
    let (group, welcome) = alice
        .create_group(
            &[
                alice.key_package(false).unwrap(),
                alice2_device.key_package(false).unwrap(),
                bob.key_package(false).unwrap(),
            ],
            &profiles,
        )
        .unwrap();
    let group_id = group.id().to_vec();
    let mut alice_store = Store::open(&dir.path().join("alice.db"), &alice_id).unwrap();
    alice_store
        .stage_group(&group, &bob_id.peer_id(), &alice.seal(&[7; 32]).unwrap(), &[])
        .unwrap();
    let mut alice = Session::open(alice_store, &[7; 32]).unwrap();
    let mut alice2 = open(&dir.path().join("alice2.db"), &alice_id, &alice2_device);
    let mut bob = open(&dir.path().join("bob.db"), &bob_id, &bob);
    for session in [&mut alice2, &mut bob] {
        session
            .stage_envelope(
                &InboxKey {
                    mailbox: [1; 32],
                    id: [1; 16],
                },
                &welcome,
                &profiles,
                &[7; 32],
            )
            .unwrap();
    }
    let writes = alice.stage_text(&group_id, b"hello", &[7; 32]).unwrap();
    for session in [&mut alice2, &mut bob] {
        for write in &writes {
            session
                .stage_envelope(
                    &InboxKey {
                        mailbox: write.mailbox(),
                        id: *write.id(),
                    },
                    &write.envelope().ciphertext,
                    &profiles,
                    &[7; 32],
                )
                .unwrap();
        }
        let replies = session.stage_text(&group_id, b"reply", &[7; 32]).unwrap();
        for write in replies {
            alice
                .stage_envelope(
                    &InboxKey {
                        mailbox: write.mailbox(),
                        id: *write.id(),
                    },
                    &write.envelope().ciphertext,
                    &profiles,
                    &[7; 32],
                )
                .unwrap();
        }
    }
    Fixture {
        _dir: dir,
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
    fixture: &Fixture,
    author: &str,
    target: [u8; 16],
    emoji: &str,
    removed: bool,
) -> Vec<crate::PreparedEnvelope> {
    session
        .stage_reaction(&fixture.group, author, target, emoji, removed, &[7; 32])
        .unwrap()
        .1
}

fn deliver(session: &mut Session, fixture: &Fixture, writes: &[crate::PreparedEnvelope]) {
    for write in writes {
        session
            .stage_envelope(
                &InboxKey {
                    mailbox: write.mailbox(),
                    id: *write.id(),
                },
                &write.envelope().ciphertext,
                &fixture.profiles,
                &[7; 32],
            )
            .unwrap();
    }
}

#[tokio::test]
async fn reactions_converge_across_devices_and_offline_restart() {
    let mut f = fixture();
    let author = f.alice_id.peer_id();
    let target = f
        .alice
        .store()
        .current_chat_messages(&author)
        .unwrap()
        .first()
        .unwrap()
        .key
        .id;
    let own = react(&mut f.alice2, &f, &author, target, "👍", false);
    deliver(&mut f.alice, &f, &own);
    let foreign = react(&mut f.bob, &f, &author, target, "😂", false);
    deliver(&mut f.alice, &f, &foreign);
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
    f.alice.store().mark_chat_read(&f.bob_id.peer_id()).unwrap();
    assert_eq!(f.alice.store().unread_reaction_count().unwrap(), 0);

    let removal = react(&mut f.bob, &f, &author, target, "😂", true);
    deliver(&mut f.alice, &f, &removal);
    let views = f
        .alice
        .store()
        .reactions_for_history(&key.group, &key.author, &[key.id])
        .unwrap();
    assert_eq!(views.len(), 1);
    assert!(views[0].mine);

    let queued = f
        .bob
        .submit_reaction(&mut [], &f.group, &author, target, "🙏", false, &[7; 32])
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
    let reopened = Store::open(&f._dir.path().join("bob.db"), &f.bob_id).unwrap();
    let after = reopened
        .due_outbound(i64::MAX)
        .unwrap()
        .into_iter()
        .map(|write| write.as_bytes().to_vec())
        .collect::<BTreeSet<_>>();
    assert_eq!(before, after);
    let mut bob_session = Session::open(reopened, &[7; 32]).unwrap();
    bob_session.retry_due(&mut [], 0, &[7; 32]).await.unwrap();
    assert!(f
        .alice2
        .store()
        .reactions_for_history(&key.group, &key.author, &[key.id])
        .unwrap()
        .iter()
        .any(|view| view.mine));
}

#[test]
fn invalid_reaction_is_refused_before_staging() {
    let mut f = fixture();
    let author = f.alice_id.peer_id();
    let target = [2; 16];
    let before = f.bob.store().due_outbound(i64::MAX).unwrap().len();
    assert!(f
        .bob
        .stage_reaction(&f.group, &author, target, "🚀", false, &[7; 32])
        .is_err());
    assert_eq!(f.bob.store().due_outbound(i64::MAX).unwrap().len(), before);
}
