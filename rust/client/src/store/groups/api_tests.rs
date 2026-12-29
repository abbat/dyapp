use crate::store::groups::{
    Group, GroupCursor, GroupEvent, GroupFlag, GroupLink, GroupMember, GroupMention, GroupRole,
    GroupSource, GroupState, LocalValue, MemberCard, GROUP_PERMISSIONS_MASK,
};
use crate::store::Store;
use dyapp_identity::Identity;

fn group(id: u8) -> Group {
    Group {
        group_id: vec![id; 32],
        state: GroupState::Member,
        epoch: 0,
        name: "Group".to_owned(),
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

fn member(group_id: u8, peer_id: &str) -> GroupMember {
    GroupMember {
        group_id: vec![group_id; 32],
        peer_id: peer_id.to_owned(),
        role: GroupRole::Member,
        state: GroupState::Member,
        source: GroupSource::AddedByMember,
        added_by: Some("owner".to_owned()),
        via_link: None,
        since_epoch: 0,
        card: LocalValue {
            value: MemberCard {
                display_name: Some(peer_id.to_owned()),
                photo: None,
                operation: None,
            },
            hlc: 0,
            device: Vec::new(),
        },
    }
}

fn store() -> (dyapp_test_support::TestDir, Store) {
    let dir = dyapp_test_support::test_dir().unwrap();
    let owner = Identity::from_secret(&[7; 32]);
    let store = Store::open(&dir.path().join("client.db"), &owner).unwrap();
    (dir, store)
}

#[test]
fn group_api_round_trip_preserves_epochs_and_lww() {
    let (_dir, store) = store();
    let mut group = group(1);
    store.save_group(&group).unwrap();
    group.name = "newer".to_owned();
    group.epoch = 1;
    store.save_group(&group).unwrap();
    group.name = "older".to_owned();
    group.epoch = 0;
    store.save_group(&group).unwrap();
    assert_eq!(store.group(&group.group_id).unwrap().unwrap().name, "newer");
    assert!(store
        .set_group_flag(&group.group_id, GroupFlag::Muted, true, 2, b"b")
        .unwrap());
    assert!(!store
        .set_group_flag(&group.group_id, GroupFlag::Muted, false, 1, b"z")
        .unwrap());
    assert!(store
        .set_group_flag(&group.group_id, GroupFlag::Muted, false, 2, b"c")
        .unwrap());
    assert!(!store.group(&group.group_id).unwrap().unwrap().muted.value);
}

#[test]
fn group_api_member_card_uses_lww() {
    let (_dir, store) = store();
    let mut member = member(1, "alice");
    member.since_epoch = 2;
    member.card.hlc = 5;
    member.card.device = b"b".to_vec();
    member.card.value.operation = Some([2; 16]);
    store.save_group_member(&member).unwrap();
    let mut older = member.clone();
    older.since_epoch = 1;
    older.role = GroupRole::Owner;
    store.save_group_member(&older).unwrap();
    assert_eq!(
        store
            .group_member(&member.group_id, "alice")
            .unwrap()
            .unwrap()
            .role,
        GroupRole::Member
    );
    let mut losing_card = member.clone();
    losing_card.card.hlc = 4;
    losing_card.card.value.display_name = Some("loser".to_owned());
    store.save_group_member(&losing_card).unwrap();
    let mut winning_card = member.clone();
    winning_card.card.device = b"c".to_vec();
    winning_card.card.value.display_name = Some("winner".to_owned());
    store.save_group_member(&winning_card).unwrap();
    assert_eq!(
        store
            .group_member(&member.group_id, "alice")
            .unwrap()
            .unwrap()
            .card
            .value
            .display_name
            .as_deref(),
        Some("winner")
    );
}

#[test]
fn group_api_links_cursors_mentions_and_events_stay_ordered() {
    let (_dir, store) = store();
    let mut link = GroupLink {
        group_id: vec![1; 32],
        link_id: [3; 16],
        sealed_secret: vec![9; 16],
        created_by: "owner".to_owned(),
        created_epoch: 1,
        revoked_epoch: None,
        expires_at_ms: None,
        max_uses: Some(2),
        approval: true,
    };
    store.save_group_link(&link).unwrap();
    assert!(store
        .revoke_group_link(&link.group_id, &link.link_id, 2)
        .unwrap());
    assert!(!store
        .revoke_group_link(&link.group_id, &link.link_id, 1)
        .unwrap());
    link.revoked_epoch = Some(2);
    assert_eq!(store.group_links(&link.group_id).unwrap(), vec![link]);
    let mut cursor = GroupCursor {
        group_id: vec![1; 32],
        topic: [4; 32],
        node: "node-a".to_owned(),
        epoch: 1,
        seq: 4,
    };
    store.save_group_cursor(&cursor).unwrap();
    cursor.seq = 3;
    store.save_group_cursor(&cursor).unwrap();
    cursor.seq = 4;
    assert_eq!(store.group_cursors(&cursor.group_id).unwrap(), vec![cursor]);
}

#[test]
fn group_api_mentions_and_events_stay_ordered() {
    let (_dir, store) = store();
    let mention = GroupMention {
        group_id: vec![1; 32],
        author: "alice".to_owned(),
        message_id: [5; 16],
        unread: true,
    };
    store.save_group_mention(&mention).unwrap();
    let mut read = mention.clone();
    read.unread = false;
    store.save_group_mention(&read).unwrap();
    assert_eq!(store.group_mentions(&read.group_id).unwrap(), vec![read]);
    for (epoch, after_arrival) in [(1, 0), (2, 0)] {
        let event = GroupEvent {
            event_order: 0,
            group_id: vec![1; 32],
            epoch,
            kind: 1,
            actor: "owner".to_owned(),
            target: Some("alice".to_owned()),
            after_arrival,
            at_ms: i64::try_from(epoch).unwrap(),
            detail: None,
        };
        assert_eq!(
            store.append_group_event(&event).unwrap(),
            i64::try_from(epoch).unwrap()
        );
    }
    let events = store.group_events(&[1; 32]).unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].event_order, 1);
    assert_eq!(events[1].event_order, 2);
}

#[test]
fn group_api_accepts_one_thousand_members_and_rejects_invalid_input() {
    let (_dir, store) = store();
    for index in 0..1000 {
        store
            .save_group_member(&member(1, &format!("peer-{index:04}")))
            .unwrap();
    }
    assert_eq!(store.group_members(&[1; 32]).unwrap().len(), 1000);
    assert!(store.save_group_member(&member(1, "overflow")).is_err());
    store.save_group_member(&member(1, "peer-0001")).unwrap();
    let mut removed = member(1, "removed");
    removed.state = GroupState::Removed;
    store.save_group_member(&removed).unwrap();
    assert!(store.save_group_member(&member(1, "still-full")).is_err());
    let mut missing = group(2);
    missing.group_id.clear();
    assert!(store.save_group(&missing).is_err());
    let mut long_name = group(2);
    long_name.name = "x".repeat(65);
    assert!(store.save_group(&long_name).is_err());
    let mut unknown_permission = group(2);
    unknown_permission.permissions = GROUP_PERMISSIONS_MASK + 1;
    assert!(store.save_group(&unknown_permission).is_err());
    let mut wrong_link = member(1, "alice");
    wrong_link.via_link = Some([1; 16]);
    assert!(store.save_group_member(&wrong_link).is_err());
    let event = GroupEvent {
        event_order: 0,
        group_id: vec![1; 32],
        epoch: 0,
        kind: 0,
        actor: "owner".to_owned(),
        target: None,
        after_arrival: 0,
        at_ms: 1,
        detail: None,
    };
    assert!(store.append_group_event(&event).is_err());
}
