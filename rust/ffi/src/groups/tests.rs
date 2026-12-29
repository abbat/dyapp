use super::{GroupEventKind, GroupFeed};
use crate::IdentityKey;
use dyapp_client::store::groups::{GroupEvent, GroupMention};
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

fn populated_feed(
    key: &IdentityKey,
    dir: &dyapp_test_support::TestDir,
) -> (std::sync::Arc<GroupFeed>, Vec<u8>, Vec<u8>) {
    let group_id = vec![1];
    let other = vec![2];
    let store = Store::open(&dir.path().join("client.db"), &key.identity).unwrap();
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
