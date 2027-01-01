use super::{GroupEventKind, GroupFeed};
use crate::IdentityKey;
use dyapp_client::chat::reaction::Reaction;
use dyapp_client::store::groups::{Group, GroupEvent, GroupMention, GroupState, LocalValue};
use dyapp_client::store::Store;

fn event(group_id: Vec<u8>, kind: u8, after_arrival: u64) -> GroupEvent {
    GroupEvent {
        event_order: 0,
        group_id,
        epoch: 1,
        kind,
        actor: "owner".into(),
        target: None,
        after_arrival,
        at_ms: 1,
        detail: None,
    }
}

fn saved_group(group_id: Vec<u8>) -> Group {
    Group {
        group_id,
        state: GroupState::Member,
        epoch: 1,
        name: "Team".into(),
        description: String::new(),
        avatar: None,
        pinned_author: None,
        pinned_message: None,
        permissions: 0,
        muted: LocalValue {
            value: false,
            hlc: 0,
            device: Vec::new(),
        },
        favorite: LocalValue {
            value: false,
            hlc: 0,
            device: Vec::new(),
        },
    }
}

fn reaction_fixture(group_id: &[u8], author: String, reactor: String) -> Reaction {
    Reaction {
        group_id: group_id.try_into().unwrap(),
        author,
        message_id: [9; 16],
        operation_id: [3; 16],
        reactor,
        device: [2; 32],
        hlc: 1,
        removed: false,
        emoji: "👍".into(),
    }
}

fn populated_feed(
    key: &IdentityKey,
    dir: &dyapp_test_support::TestDir,
) -> (std::sync::Arc<GroupFeed>, Vec<u8>, Vec<u8>) {
    let group_id = vec![1; 16];
    let other = vec![2; 16];
    let mut store = Store::open(&dir.path().join("client.db"), &key.identity).unwrap();
    store.save_group(&saved_group(group_id.clone())).unwrap();
    store.save_group(&saved_group(other.clone())).unwrap();
    store
        .record_chat_text(
            &dyapp_client::store::messages::MessageKey {
                group: group_id.clone(),
                author: key.peer_id(),
                id: [9; 16],
            },
            b"hello",
        )
        .unwrap();
    store
        .append_group_event(&event(group_id.clone(), 1, 0))
        .unwrap();
    store
        .append_group_event(&event(group_id.clone(), 99, 1))
        .unwrap();
    store
        .append_group_event(&event(other.clone(), 2, 0))
        .unwrap();
    store
        .save_group_mention(&GroupMention {
            group_id: group_id.clone(),
            author: "author".into(),
            message_id: [7; 16],
            unread: true,
        })
        .unwrap();
    (
        GroupFeed::new(dir.path().to_string_lossy().into_owned()),
        group_id,
        other,
    )
}

#[test]
fn feed_projects_kinds_unread_state_and_scoped_clear() {
    let dir = dyapp_test_support::test_dir().unwrap();
    let key = IdentityKey::generate().unwrap();
    let (feed, group_id, other) = populated_feed(&key, &dir);
    let events = feed.events(key.clone(), group_id.clone()).unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(events.first().unwrap().kind, GroupEventKind::Created);
    assert_eq!(events.get(1).unwrap().kind, GroupEventKind::Neutral(99));
    feed.set_mention_unread(
        key.clone(),
        group_id.clone(),
        "author".into(),
        [7; 16].to_vec(),
        false,
    )
    .unwrap();
    assert!(
        !feed
            .mentions(key.clone(), group_id.clone())
            .unwrap()
            .first()
            .unwrap()
            .unread
    );
    assert_eq!(feed.clear(key.clone(), group_id.clone()).unwrap(), 3);
    assert_eq!(feed.events(key.clone(), group_id.clone()).unwrap().len(), 0);
    assert_eq!(feed.mentions(key.clone(), group_id).unwrap().len(), 0);
    assert_eq!(feed.events(key, other).unwrap().len(), 1);
}

#[test]
fn feed_projects_current_messages_only_for_the_requested_group() {
    let dir = dyapp_test_support::test_dir().unwrap();
    let key = IdentityKey::generate().unwrap();
    let (feed, group_id, other) = populated_feed(&key, &dir);
    let mut store = Store::open(&dir.path().join("client.db"), &key.identity).unwrap();
    store
        .apply_reaction(
            &reaction_fixture(&group_id, key.peer_id(), key.peer_id()),
            1000,
        )
        .unwrap();
    drop(store);
    let messages = feed.messages(key.clone(), group_id).unwrap();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages.first().unwrap().text.as_deref(), Some("hello"));
    assert_eq!(messages.first().unwrap().id, [9; 16].to_vec());
    assert_eq!(messages.first().unwrap().reactions.len(), 1);
    assert!(messages.first().unwrap().reactions[0].mine);
    assert_eq!(feed.messages(key, other).unwrap(), Vec::new());
}

#[test]
fn group_reaction_read_is_scoped_and_durable() {
    let dir = dyapp_test_support::test_dir().unwrap();
    let key = IdentityKey::generate().unwrap();
    let (feed, group_id, other) = populated_feed(&key, &dir);
    let mut store = Store::open(&dir.path().join("client.db"), &key.identity).unwrap();
    store
        .record_chat_text(
            &dyapp_client::store::messages::MessageKey {
                group: other.clone(),
                author: key.peer_id(),
                id: [9; 16],
            },
            b"other",
        )
        .unwrap();
    for group in [&group_id, &other] {
        store
            .apply_reaction(
                &reaction_fixture(group, key.peer_id(), "ab".repeat(32)),
                1000,
            )
            .unwrap();
    }
    drop(store);

    assert_eq!(
        feed.mark_reactions_read(key.clone(), group_id.clone())
            .unwrap(),
        1
    );
    let cleared = feed.messages(key.clone(), group_id.clone()).unwrap();
    let unread = feed.messages(key.clone(), other).unwrap();
    assert!(!cleared[0].reactions[0].unread);
    assert!(unread[0].reactions[0].unread);
    drop(feed);

    let reopened = GroupFeed::new(dir.path().to_string_lossy().into_owned());
    let persisted = reopened.messages(key.clone(), group_id.clone()).unwrap();
    assert!(!persisted[0].reactions[0].unread);
    assert_eq!(reopened.mark_reactions_read(key, group_id).unwrap(), 0);
}
