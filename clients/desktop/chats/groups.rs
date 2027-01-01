//! Read-only group projections for the active identity.

use std::path::Path;
use std::sync::Arc;

use super::view::MessageView;
use dyapp_client::store::groups::{Group, GroupEvent, GroupMember, GroupMention};
use dyapp_identity::Identity;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum GroupState {
    Invited,
    Member,
    Left,
    Removed,
    AwaitingApproval,
    Banned,
}

impl From<dyapp_messaging::mls::GroupState> for GroupState {
    fn from(value: dyapp_messaging::mls::GroupState) -> Self {
        match value {
            dyapp_messaging::mls::GroupState::Invited => Self::Invited,
            dyapp_messaging::mls::GroupState::Member => Self::Member,
            dyapp_messaging::mls::GroupState::Left => Self::Left,
            dyapp_messaging::mls::GroupState::Removed => Self::Removed,
            dyapp_messaging::mls::GroupState::AwaitingApproval => Self::AwaitingApproval,
            dyapp_messaging::mls::GroupState::Banned => Self::Banned,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum GroupRole {
    Owner,
    Admin,
    Member,
}

impl From<dyapp_messaging::mls::GroupRole> for GroupRole {
    fn from(value: dyapp_messaging::mls::GroupRole) -> Self {
        match value {
            dyapp_messaging::mls::GroupRole::Owner => Self::Owner,
            dyapp_messaging::mls::GroupRole::Admin => Self::Admin,
            dyapp_messaging::mls::GroupRole::Member => Self::Member,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum GroupSource {
    AddedByMember,
    JoinedThroughLink,
}

impl From<dyapp_messaging::mls::GroupSource> for GroupSource {
    fn from(value: dyapp_messaging::mls::GroupSource) -> Self {
        match value {
            dyapp_messaging::mls::GroupSource::AddedByMember => Self::AddedByMember,
            dyapp_messaging::mls::GroupSource::JoinedThroughLink => Self::JoinedThroughLink,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GroupView {
    pub group_id: Vec<u8>,
    pub state: GroupState,
    pub epoch: u64,
    pub name: String,
    pub description: String,
    pub avatar: Option<Vec<u8>>,
    pub pinned_author: Option<String>,
    pub pinned_message: Option<Vec<u8>>,
    pub permissions: u32,
    pub muted: bool,
    pub favorite: bool,
}

impl From<Group> for GroupView {
    fn from(value: Group) -> Self {
        Self {
            group_id: value.group_id,
            state: value.state.into(),
            epoch: value.epoch,
            name: value.name,
            description: value.description,
            avatar: value.avatar,
            pinned_author: value.pinned_author,
            pinned_message: value.pinned_message.map(|id| id.to_vec()),
            permissions: value.permissions,
            muted: value.muted.value,
            favorite: value.favorite.value,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GroupMemberView {
    pub peer_id: String,
    pub role: GroupRole,
    pub state: GroupState,
    pub source: GroupSource,
    pub added_by: Option<String>,
    pub via_link: Option<Vec<u8>>,
    pub since_epoch: u64,
    pub display_name: Option<String>,
    pub photo: Option<Vec<u8>>,
}

impl From<GroupMember> for GroupMemberView {
    fn from(value: GroupMember) -> Self {
        Self {
            peer_id: value.peer_id,
            role: value.role.into(),
            state: value.state.into(),
            source: value.source.into(),
            added_by: value.added_by,
            via_link: value.via_link.map(|id| id.to_vec()),
            since_epoch: value.since_epoch,
            display_name: value.card.value.display_name,
            photo: value.card.value.photo,
        }
    }
}

pub(crate) mod group_writes;

pub(super) fn check_group_id(group_id: &[u8]) -> Result<(), String> {
    if group_id.len() == 16 {
        Ok(())
    } else {
        Err("groupId".into())
    }
}

pub(crate) fn read_groups(dir: &Path, identity: &Identity) -> Result<Vec<GroupView>, String> {
    super::open(dir, identity)?
        .groups()
        .map(|groups| groups.into_iter().map(GroupView::from).collect())
        .map_err(|error| error.to_string())
}

pub(crate) fn read_group(
    dir: &Path,
    identity: &Identity,
    group_id: &[u8],
) -> Result<Option<GroupView>, String> {
    check_group_id(group_id)?;
    super::open(dir, identity)?
        .group(group_id)
        .map(|group| group.map(GroupView::from))
        .map_err(|error| error.to_string())
}

pub(crate) fn read_group_members(
    dir: &Path,
    identity: &Identity,
    group_id: &[u8],
) -> Result<Vec<GroupMemberView>, String> {
    check_group_id(group_id)?;
    super::open(dir, identity)?
        .group_members(group_id)
        .map(|members| members.into_iter().map(GroupMemberView::from).collect())
        .map_err(|error| error.to_string())
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GroupEventView {
    pub kind: u8,
    pub actor: String,
    pub target: Option<String>,
    pub epoch: u64,
    pub event_order: i64,
    pub after_arrival: u64,
    pub at_ms: i64,
    pub detail: Option<Vec<u8>>,
}

impl From<GroupEvent> for GroupEventView {
    fn from(value: GroupEvent) -> Self {
        Self {
            kind: value.kind,
            actor: value.actor,
            target: value.target,
            epoch: value.epoch,
            event_order: value.event_order,
            after_arrival: value.after_arrival,
            at_ms: value.at_ms,
            detail: value.detail,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GroupMentionView {
    pub author: String,
    pub message_id: Vec<u8>,
    pub unread: bool,
}

impl From<GroupMention> for GroupMentionView {
    fn from(value: GroupMention) -> Self {
        Self {
            author: value.author,
            message_id: value.message_id.to_vec(),
            unread: value.unread,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum GroupFeedItemView {
    Message {
        arrival_order: u64,
        message: Box<MessageView>,
    },
    Event {
        event: GroupEventView,
    },
}

impl GroupFeedItemView {
    fn order(&self) -> (u64, i64) {
        match self {
            Self::Message { arrival_order, .. } => (*arrival_order, 0),
            Self::Event { event } => (event.after_arrival, event.event_order),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GroupHistoryView {
    pub group: GroupView,
    pub items: Vec<GroupFeedItemView>,
    pub mentions: Vec<GroupMentionView>,
}

fn read_group_history(
    dir: &Path,
    identity: &Identity,
    group_id: &[u8],
) -> Result<GroupHistoryView, String> {
    check_group_id(group_id)?;
    let store = super::open(dir, identity)?;
    let group = read_group(dir, identity, group_id)?.ok_or("unknownGroup")?;
    let (arrivals, mut messages): (Vec<_>, Vec<_>) = store
        .current_group_messages(group_id)
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|(message, arrival)| (arrival, MessageView::from(message)))
        .unzip();
    super::view::project_reactions(&store, &mut messages)?;
    let mut items = messages
        .into_iter()
        .zip(arrivals)
        .map(|(message, arrival_order)| GroupFeedItemView::Message {
            arrival_order,
            message: Box::new(message),
        })
        .chain(
            store
                .group_events(group_id)
                .map_err(|error| error.to_string())?
                .into_iter()
                .map(|event| GroupFeedItemView::Event {
                    event: event.into(),
                }),
        )
        .collect::<Vec<_>>();
    items.sort_by_key(GroupFeedItemView::order);
    let mentions = store
        .group_mentions(group_id)
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(GroupMentionView::from)
        .collect();
    Ok(GroupHistoryView {
        group,
        items,
        mentions,
    })
}

fn clear_group_reaction_unread(
    dir: &Path,
    identity: &Identity,
    group_id: &[u8],
) -> Result<usize, String> {
    check_group_id(group_id)?;
    super::open(dir, identity)?
        .mark_group_reactions_read(group_id)
        .map_err(|error| error.to_string())
}

/// Authoritative groups for the active identity.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command state and request values by value"
)]
pub(crate) fn groups(
    state: tauri::State<'_, crate::IdentityState>,
) -> Result<Vec<GroupView>, String> {
    let lease = state.lease()?;
    let (identity, dir) = lease.active();
    read_groups(dir, identity)
}

/// One authoritative group for the active identity.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command state and request values by value"
)]
pub(crate) fn group(
    state: tauri::State<'_, crate::IdentityState>,
    group_id: Vec<u8>,
) -> Result<Option<GroupView>, String> {
    let lease = state.lease()?;
    let (identity, dir) = lease.active();
    read_group(dir, identity, &group_id)
}

/// Members of one authoritative group for the active identity.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command state and request values by value"
)]
pub(crate) fn group_members(
    state: tauri::State<'_, crate::IdentityState>,
    group_id: Vec<u8>,
) -> Result<Vec<GroupMemberView>, String> {
    let lease = state.lease()?;
    let (identity, dir) = lease.active();
    read_group_members(dir, identity, &group_id)
}

/// Group history with deterministic message/event order and unread mentions.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command state and request values by value"
)]
pub(crate) fn group_history(
    state: tauri::State<'_, crate::IdentityState>,
    group_id: Vec<u8>,
) -> Result<GroupHistoryView, String> {
    let lease = state.lease()?;
    let (identity, dir) = lease.active();
    read_group_history(dir, identity, &group_id)
}

/// Clear reaction unread flags after a visible standalone group is opened.
#[tauri::command]
pub(crate) async fn mark_group_reactions_read(
    state: tauri::State<'_, crate::IdentityState>,
    sessions: tauri::State<'_, super::Sessions>,
    group_id: Vec<u8>,
) -> Result<usize, String> {
    let lease = state.lease()?;
    let (identity, dir) = lease.active().clone();
    let sessions = Arc::clone(&sessions.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _lease = lease;
        let _session = sessions.lock().map_err(|e| e.to_string())?;
        clear_group_reaction_unread(&dir, &identity, &group_id)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use dyapp_client::chat::reaction::Reaction;
    use dyapp_client::store::groups::{
        GroupRole as CoreRole, GroupSource as CoreSource, GroupState as CoreState, LocalValue,
        MemberCard,
    };

    fn save_projection(store: &dyapp_client::store::Store, identity: &Identity, group_id: &[u8]) {
        store
            .save_group(&Group {
                group_id: group_id.to_vec(),
                state: CoreState::Member,
                epoch: 2,
                name: "Team".into(),
                description: "Bounded group".into(),
                avatar: None,
                pinned_author: None,
                pinned_message: None,
                permissions: dyapp_messaging::mls::GROUP_PERMISSIONS_MASK,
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
            })
            .unwrap();
        store
            .save_group_member(&GroupMember {
                group_id: group_id.to_vec(),
                peer_id: identity.peer_id(),
                role: CoreRole::Owner,
                state: CoreState::Member,
                source: CoreSource::AddedByMember,
                added_by: None,
                via_link: None,
                since_epoch: 1,
                card: LocalValue {
                    value: MemberCard {
                        display_name: Some("Owner".into()),
                        photo: None,
                        operation: None,
                    },
                    hlc: 0,
                    device: Vec::new(),
                },
            })
            .unwrap();
    }

    #[test]
    fn reads_group_and_member_projection_with_identity_isolation() {
        let dir = dyapp_test_support::test_dir().unwrap();
        let identity = Identity::try_generate().unwrap();
        let store = super::super::open(dir.path(), &identity).unwrap();
        let group_id = vec![7; 16];
        save_projection(&store, &identity, &group_id);

        let groups = read_groups(dir.path(), &identity).unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].name, "Team");
        assert_eq!(groups[0].epoch, 2);
        assert_eq!(groups[0].state, GroupState::Member);
        assert_eq!(
            read_group(dir.path(), &identity, &group_id).unwrap(),
            Some(groups[0].clone())
        );
        let members = read_group_members(dir.path(), &identity, &group_id).unwrap();
        assert_eq!(members.len(), 1);
        assert_eq!(members[0].role, GroupRole::Owner);
        assert_eq!(members[0].display_name.as_deref(), Some("Owner"));
        assert_eq!(
            read_group(dir.path(), &identity, &[]).unwrap_err(),
            "groupId"
        );

        let other_dir = dyapp_test_support::test_dir().unwrap();
        let other = Identity::try_generate().unwrap();
        assert_eq!(read_groups(other_dir.path(), &other).unwrap(), Vec::new());
        assert_eq!(
            read_group(other_dir.path(), &other, &group_id).unwrap(),
            None
        );
        assert_eq!(
            read_group_members(other_dir.path(), &other, &group_id).unwrap(),
            Vec::new()
        );
    }

    fn history_session(
        dir: &Path,
        identity: &Identity,
        device_key: &Identity,
        bob: &Identity,
        bob_device: &dyapp_messaging::mls::Device,
    ) -> (dyapp_client::session::Session, Vec<u8>) {
        let store = super::super::open(dir, identity).unwrap();
        let mut session =
            dyapp_client::session::Session::open_or_create(store, identity, device_key, &[7; 32])
                .unwrap();
        let own = dyapp_profile::Profile {
            version: 1,
            devices: vec![session.certificate().unwrap()],
            ..Default::default()
        }
        .sign(identity);
        let bob_profile = dyapp_profile::Profile {
            version: 1,
            devices: vec![bob_device.certificate().clone()],
            ..Default::default()
        }
        .sign(bob);
        let profiles = vec![
            dyapp_profile::verify(&own).unwrap(),
            dyapp_profile::verify(&bob_profile).unwrap(),
        ];
        let mailbox =
            dyapp_client::mailbox(&bob_device.device_key().unwrap().try_into().unwrap()).to_vec();
        let (group_id, _) = session
            .create_group(
                "Team",
                "",
                &[(mailbox, bob_device.key_package(false).unwrap())],
                &profiles,
                &[7; 32],
            )
            .unwrap();
        (session, group_id)
    }

    fn history_fixture() -> (dyapp_test_support::TestDir, Identity, Identity, Vec<u8>) {
        let dir = dyapp_test_support::test_dir().unwrap();
        let identity = Identity::try_generate().unwrap();
        let device_key = Identity::try_generate().unwrap();
        let bob = Identity::try_generate().unwrap();
        let bob_device = dyapp_messaging::mls::Device::new(
            &bob,
            Identity::try_generate().unwrap().public_key(),
            1,
        )
        .unwrap();
        let (mut session, group_id) =
            history_session(dir.path(), &identity, &device_key, &bob, &bob_device);
        session.stage_text(&group_id, b"first", &[7; 32]).unwrap();
        session.stage_text(&group_id, b"second", &[7; 32]).unwrap();
        let store = super::super::open(dir.path(), &identity).unwrap();
        store
            .append_group_event(&GroupEvent {
                event_order: 0,
                group_id: group_id.clone(),
                epoch: 2,
                kind: 99,
                actor: bob.peer_id(),
                target: None,
                after_arrival: 1,
                at_ms: 100,
                detail: None,
            })
            .unwrap();
        store
            .save_group_mention(&GroupMention {
                group_id: group_id.clone(),
                author: bob.peer_id(),
                message_id: [9; 16],
                unread: true,
            })
            .unwrap();
        (dir, identity, bob, group_id)
    }

    fn assert_message(item: &GroupFeedItemView, arrival: u64, text: &str) {
        match item {
            GroupFeedItemView::Message {
                arrival_order,
                message,
            } => {
                assert_eq!(*arrival_order, arrival);
                assert_eq!(message.text.as_deref(), Some(text));
            }
            GroupFeedItemView::Event { .. } => panic!("message expected"),
        }
    }

    fn apply_group_reaction(
        dir: &std::path::Path,
        identity: &Identity,
        reactor: &Identity,
        group_id: &[u8],
    ) {
        let mut store = super::super::open(dir, identity).unwrap();
        let target = store
            .current_group_messages(group_id)
            .unwrap()
            .first()
            .unwrap()
            .0
            .key
            .clone();
        store
            .apply_reaction(
                &Reaction {
                    group_id: target.group.try_into().unwrap(),
                    author: target.author,
                    message_id: target.id,
                    operation_id: [9; 16],
                    reactor: reactor.peer_id(),
                    device: [2; 32],
                    hlc: 1,
                    removed: false,
                    emoji: "👍".into(),
                },
                1000,
            )
            .unwrap();
    }

    fn assert_group_reaction(item: &GroupFeedItemView) {
        match item {
            GroupFeedItemView::Message { message, .. } => {
                assert_eq!(message.reactions.len(), 1);
                assert_eq!(message.reactions[0].emoji, "👍");
                assert!(message.reactions[0].mine);
            }
            GroupFeedItemView::Event { .. } => panic!("message expected"),
        }
    }

    #[test]
    fn group_history_orders_messages_events_mentions_and_reactions() {
        let (dir, identity, _, group_id) = history_fixture();
        apply_group_reaction(dir.path(), &identity, &identity, &group_id);
        let history = read_group_history(dir.path(), &identity, &group_id).unwrap();
        assert_eq!(history.items.len(), 4);
        match &history.items[0] {
            GroupFeedItemView::Event { event } => {
                assert_eq!(event.kind, dyapp_client::store::groups::GROUP_EVENT_CREATED);
            }
            GroupFeedItemView::Message { .. } => panic!("creation event expected"),
        }
        assert_message(&history.items[1], 1, "first");
        assert_group_reaction(&history.items[1]);
        match &history.items[2] {
            GroupFeedItemView::Event { event } => {
                assert_eq!(event.kind, 99);
                assert_eq!(event.after_arrival, 1);
            }
            GroupFeedItemView::Message { .. } => panic!("event expected"),
        }
        let serialized = serde_json::to_value(&history.items[2]).unwrap();
        assert_eq!(serialized["kind"], "event");
        assert_eq!(serialized["event"]["kind"], 99);
        assert!(serialized.get("actor").is_none());
        assert_message(&history.items[3], 2, "second");
        assert_eq!(history.mentions.len(), 1);
        assert!(history.mentions[0].unread);
        assert_eq!(
            read_group_history(dir.path(), &identity, &[]).unwrap_err(),
            "groupId"
        );
    }

    #[test]
    fn group_reaction_read_is_durable_and_preserves_mentions() {
        let (dir, identity, bob, group_id) = history_fixture();
        apply_group_reaction(dir.path(), &identity, &bob, &group_id);
        assert_eq!(
            clear_group_reaction_unread(dir.path(), &identity, &group_id),
            Ok(1)
        );
        assert_eq!(
            clear_group_reaction_unread(dir.path(), &identity, &group_id),
            Ok(0)
        );
        let store = super::super::open(dir.path(), &identity).unwrap();
        assert_eq!(store.unread_reaction_count().unwrap(), 0);
        assert!(store.group_mentions(&group_id).unwrap()[0].unread);
    }
}
