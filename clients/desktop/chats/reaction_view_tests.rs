use super::*;

#[test]
fn chat_history_contains_current_reactions() {
    use dyapp_client::chat::reaction::Reaction;
    let dir = temp_dir();
    let alice = Identity::try_generate().unwrap();
    let bob = Identity::try_generate().unwrap();
    let alice_device = dyapp_messaging::mls::Device::new(
        &alice,
        Identity::try_generate().unwrap().public_key(),
        1,
    )
    .unwrap();
    let bob_device =
        dyapp_messaging::mls::Device::new(&bob, Identity::try_generate().unwrap().public_key(), 1)
            .unwrap();
    let profile = |identity: &Identity, device: &dyapp_messaging::mls::Device| {
        dyapp_profile::Profile {
            version: 1,
            devices: vec![device.certificate().clone()],
            ..Default::default()
        }
        .sign(identity)
    };
    let profiles = vec![
        dyapp_profile::verify(&profile(&alice, &alice_device)).unwrap(),
        dyapp_profile::verify(&profile(&bob, &bob_device)).unwrap(),
    ];
    let mut store = open(&dir, &alice).unwrap();
    store
        .stage_outbound(&alice_device.seal(&[7; 32]).unwrap(), &[])
        .unwrap();
    let mut session = Session::open(store, &[7; 32]).unwrap();
    let (group_id, _) = session
        .create_group(
            "Team",
            "",
            &[(
                crate::chat::device_mailbox(bob_device.certificate()).unwrap(),
                bob_device.key_package(false).unwrap(),
            )],
            &profiles,
            &[7; 32],
        )
        .unwrap();
    session.stage_text(&group_id, b"hello", &[7; 32]).unwrap();
    let target = session
        .store()
        .current_chat_messages(&bob.peer_id())
        .unwrap()
        .first()
        .unwrap()
        .key
        .clone();
    let reaction = Reaction {
        group_id: target.group,
        author: target.author,
        message_id: target.id,
        operation_id: [9; 16],
        reactor: bob.peer_id(),
        device: [2; 32],
        hlc: 1,
        removed: false,
        emoji: "👍".into(),
    };
    drop(session);
    let mut store = open(&dir, &alice).unwrap();
    store.stage_reaction_inbound(&reaction, 1000).unwrap();
    let history = chat_history(&dir, &alice, &bob.peer_id()).unwrap();
    let view = &history.messages[0].reactions[0];
    assert_eq!(view.count, 1);
    assert!(!view.mine);
    assert_eq!(view.reactors, vec![bob.peer_id()]);
    assert!(!view.pending);
    let rows = chat_rows(&dir, &alice).unwrap();
    assert_eq!(rows[0].last_reaction.as_ref().unwrap().emoji, "👍");
    assert_eq!(rows[0].unread_count, 1);
    assert!(matches!(
        rows[0].preview.body,
        dyapp_client::chat_preview::ChatPreviewBody::Reaction { .. }
    ));
}
