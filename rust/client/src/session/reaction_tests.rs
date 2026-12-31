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
    welcome: &[u8],
    group_id: &[u8],
    profiles: &[dyapp_profile::VerifiedProfile],
) {
    session
        .stage_envelope(
            &InboxKey {
                mailbox: [1; 32],
                id: [1; 16],
            },
            welcome,
            profiles,
            &[7; 32],
        )
        .unwrap();
    let group = session
        .groups
        .iter()
        .find(|group| group.id() == group_id)
        .unwrap();
    let sealed = session.store.sealed_device().unwrap().unwrap();
    let peer = profiles
        .iter()
        .find(|profile| profile.peer_id != session.store.owner_peer_id())
        .unwrap();
    session
        .store
        .stage_group(group, peer, &sealed, &[])
        .unwrap();
}

fn fixture() -> Fixture {
    let dir = dyapp_test_support::test_dir().unwrap();
    let (alice_id, alice, mut alice_profile) = person();
    let (bob_id, bob, bob_profile) = person();
    let alice2_device =
        Device::new(&alice_id, Identity::try_generate().unwrap().public_key(), 2).unwrap();
    include_device(&mut alice_profile, &alice2_device);
    let profiles = vec![alice_profile, bob_profile.clone()];
    let (group, welcome) = alice
        .create_group(
            &[
                alice2_device.key_package(false).unwrap(),
                bob.key_package(false).unwrap(),
            ],
            &profiles,
        )
        .unwrap();
    let group_id = group.id().to_vec();
    let mut alice_store = Store::open(&dir.path().join("alice.db"), &alice_id).unwrap();
    alice_store
        .stage_group(&group, &bob_profile, &alice.seal(&[7; 32]).unwrap(), &[])
        .unwrap();
    let mut alice = Session::open(alice_store, &[7; 32]).unwrap();
    let mut alice2 = open(&dir.path().join("alice2.db"), &alice_id, &alice2_device);
    let mut bob = open(&dir.path().join("bob.db"), &bob_id, &bob);
    for session in [&mut alice2, &mut bob] {
        join_group(session, &welcome, &group_id, &profiles);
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
) -> Vec<crate::PreparedEnvelope> {
    let key = MessageKey {
        group: group.to_vec(),
        author: author.to_owned(),
        id: target,
    };
    session
        .stage_reaction(&key, emoji, removed, &[7; 32])
        .unwrap()
        .1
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
    let own = react(&mut f.alice2, &f.group, &author, target, "👍", false);
    deliver(&mut f.alice, &f.profiles, &own);
    let foreign = react(&mut f.bob, &f.group, &author, target, "😂", false);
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
    f.alice.mark_chat_read(&f.bob_id.peer_id()).unwrap();
    assert_eq!(f.alice.store().unread_reaction_count().unwrap(), 0);

    let removal = react(&mut f.bob, &f.group, &author, target, "😂", true);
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
    let target = f
        .alice
        .store()
        .current_chat_messages(&author)
        .unwrap()
        .first()
        .unwrap()
        .key
        .id;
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
    let key = MessageKey {
        group: f.group.clone(),
        author,
        id: target,
    };
    assert!(f.bob.stage_reaction(&key, "🚀", false, &[7; 32]).is_err());
    assert_eq!(f.bob.store().due_outbound(i64::MAX).unwrap().len(), before);
}
