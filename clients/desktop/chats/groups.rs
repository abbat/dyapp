//! Read-only group projections for the active identity.

use std::path::Path;

use dyapp_client::store::groups::{Group, GroupMember};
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

fn check_group_id(group_id: &[u8]) -> Result<(), String> {
    if group_id.len() == 32 {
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

/// Authoritative groups for the active identity.
#[tauri::command]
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

#[cfg(test)]
mod tests {
    use super::*;
    use dyapp_client::store::groups::{
        GroupRole as CoreRole, GroupSource as CoreSource, GroupState as CoreState, LocalValue,
        MemberCard,
    };

    #[test]
    fn reads_group_and_member_projection_with_identity_isolation() {
        let dir = dyapp_test_support::test_dir().unwrap();
        let identity = Identity::try_generate().unwrap();
        let store = super::super::open(dir.path(), &identity).unwrap();
        let group_id = vec![7; 32];
        store
            .save_group(&Group {
                group_id: group_id.clone(),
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
                group_id: group_id.clone(),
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
}
