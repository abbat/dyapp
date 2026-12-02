//! Reversible block and permanent unmatch over two distinct linked mailboxes.

use super::{DeviceSession, SEAL};
use dyapp_client::chat::PeerChange;
use dyapp_client::session::Session;
use dyapp_client::store::{messages::MessageKey, Conversation};
use dyapp_profile::VerifiedProfile;
use std::slice::from_mut;

pub(super) fn assert_open_history(first: &Session, second: &Session, peer: &str) -> MessageKey {
    let rows = first.store().chat_rows().unwrap();
    let message = rows[0].last_message.as_ref().unwrap().key.clone();
    for session in [first, second] {
        assert!(session.likes(peer).unwrap().matched());
        assert_eq!(session.conversation(peer).unwrap(), Conversation::Open);
        assert!(session.store().chat_message(&message).unwrap().is_some());
    }
    message
}

pub(super) async fn sync_block(
    phone: DeviceSession<'_>,
    laptop: DeviceSession<'_>,
    linked: &[VerifiedProfile],
    peer: &str,
    message: &MessageKey,
) {
    // Whichever mailbox is first starts the private owner group. Its recipient already has the
    // pair group and needs another KeyPackage from its current sealed session.
    let (first, second) = if phone.1.mailbox() < laptop.1.mailbox() {
        (phone, laptop)
    } else {
        (laptop, phone)
    };
    let (sender, source) = first;
    let (receiver, destination) = second;
    receiver
        .publish_key_packages(&mut destination.node, &destination.device_key, 1, &SEAL)
        .await
        .unwrap();
    assert!(sender
        .join_own_devices(from_mut(&mut source.node), &linked[0], 1_000_000, &SEAL)
        .await
        .unwrap());
    receiver
        .receive(
            from_mut(&mut destination.node),
            &destination.device_key,
            linked,
            &SEAL,
        )
        .await
        .unwrap();
    assert_eq!(receiver.own_group().unwrap(), sender.own_group().unwrap());

    for blocked in [true, false] {
        sender
            .change_peer(
                from_mut(&mut source.node),
                peer,
                PeerChange::Blocked(blocked),
                &SEAL,
            )
            .await
            .unwrap();
        assert_eq!(sender.store().blocked(peer).unwrap(), blocked);
        assert_ne!(receiver.store().blocked(peer).unwrap(), blocked);
        receiver
            .receive(
                from_mut(&mut destination.node),
                &destination.device_key,
                linked,
                &SEAL,
            )
            .await
            .unwrap();
        assert_eq!(receiver.store().blocked(peer).unwrap(), blocked);
        for session in [&*sender, &*receiver] {
            assert!(session.store().chat_message(message).unwrap().is_some());
        }
    }
}

pub(super) fn assert_unmatched_history_erased(
    devices: [&Session; 2],
    peer: &str,
    message: &MessageKey,
) {
    for session in devices {
        assert!(!session.likes(peer).unwrap().ours);
        assert_eq!(session.conversation(peer).unwrap(), Conversation::Closed);
        assert!(session.store().chat_message(message).unwrap().is_none());
        assert!(session.store().chat_rows().unwrap().is_empty());
    }
}
