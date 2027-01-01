use super::tests::temp_dir;
use super::*;

fn reaction_device(identity: &Identity) -> dyapp_messaging::mls::Device {
    dyapp_messaging::mls::Device::new(identity, Identity::try_generate().unwrap().public_key(), 1)
        .unwrap()
}

fn reaction_profile(
    identity: &Identity,
    device: &dyapp_messaging::mls::Device,
) -> dyapp_profile::VerifiedProfile {
    dyapp_profile::verify(
        &dyapp_profile::Profile {
            version: 1,
            devices: vec![device.certificate().clone()],
            ..Default::default()
        }
        .sign(identity),
    )
    .unwrap()
}

fn staged_reaction(dir: &std::path::Path) -> (Identity, dyapp_client::chat::reaction::Reaction) {
    use dyapp_client::chat::reaction::Reaction;
    let alice = Identity::try_generate().unwrap();
    let bob = Identity::try_generate().unwrap();
    let alice_device = reaction_device(&alice);
    let bob_device = reaction_device(&bob);
    let profiles = vec![
        reaction_profile(&alice, &alice_device),
        reaction_profile(&bob, &bob_device),
    ];
    let mut store = open(dir, &alice).unwrap();
    store
        .stage_outbound(&alice_device.seal(&[7; 32]).unwrap(), &[])
        .unwrap();
    let mut session = Session::open(store, &[7; 32]).unwrap();
    session
        .stage_text_to(
            &profiles,
            &[(
                dyapp_client::chat::device_mailbox(bob_device.certificate()).unwrap(),
                bob_device.key_package(false).unwrap(),
            )],
            b"hello",
            &[7; 32],
        )
        .unwrap();
    let target_message = session
        .store()
        .current_chat_messages(&bob.peer_id())
        .unwrap()
        .first()
        .unwrap()
        .clone();
    let original_hlc = target_message.original_hlc.unwrap();
    let target = target_message.key;
    (
        alice,
        Reaction {
            group_id: target.group.try_into().unwrap(),
            author: target.author,
            message_id: target.id,
            operation_id: [9; 16],
            reactor: bob.peer_id(),
            device: [2; 32],
            hlc: u64::from(original_hlc).saturating_add(1),
            removed: false,
            emoji: "👍".into(),
        },
    )
}

#[test]
fn chat_history_contains_current_reactions() {
    let dir = temp_dir();
    let (alice, reaction) = staged_reaction(&dir);
    let bob = reaction.reactor.clone();
    let mut store = open(&dir, &alice).unwrap();
    let hlc = dyapp_messaging::Timestamp::from(reaction.hlc);
    store.apply_reaction(&reaction, hlc.wall_ms()).unwrap();
    let history = chat_history(&dir, &alice, &bob).unwrap();
    let view = &history.messages[0].reactions[0];
    assert_eq!(view.count, 1);
    assert!(!view.mine);
    assert_eq!(view.reactors, vec![bob.clone()]);
    assert!(!view.pending);
    let rows = chat_rows(&dir, &alice).unwrap();
    assert_eq!(rows[0].unread_count, 1);
    assert!(matches!(
        rows[0].preview.body,
        dyapp_client::chat_preview::ChatPreviewBody::Reaction { .. }
    ));
}
