#![expect(
    missing_docs,
    reason = "typed metadata mirrors docs/design/group-chats.md"
)]

use super::Error;
use openmls::prelude::*;
use prost::Message;
use std::collections::HashSet;

pub const MAX_GROUP_MEMBERS: u32 = 1000;
pub const PERMISSION_ADD_MEMBERS: u32 = 1;
pub const PERMISSION_REMOVE_MEMBERS: u32 = 1 << 1;
pub const PERMISSION_EDIT_INFO: u32 = 1 << 2;
pub const PERMISSION_PIN: u32 = 1 << 3;
pub const PERMISSION_MANAGE_LINKS: u32 = 1 << 4;
pub const PERMISSION_CHANGE_ROLES: u32 = 1 << 5;
pub const PERMISSION_BAN: u32 = 1 << 6;
pub const GROUP_PERMISSIONS_MASK: u32 = PERMISSION_ADD_MEMBERS
    | PERMISSION_REMOVE_MEMBERS
    | PERMISSION_EDIT_INFO
    | PERMISSION_PIN
    | PERMISSION_MANAGE_LINKS
    | PERMISSION_CHANGE_ROLES
    | PERMISSION_BAN;

/// Private extension carrying the complete epoch-versioned group membership projection.
pub const GROUP_METADATA_EXTENSION: u16 = 0x4459;

pub(crate) fn metadata_capabilities() -> Capabilities {
    Capabilities::builder()
        .extensions(vec![
            ExtensionType::LastResort,
            ExtensionType::Unknown(GROUP_METADATA_EXTENSION),
        ])
        .build()
}

pub(crate) fn required_capabilities() -> Result<Extensions<GroupContext>, Error> {
    let capabilities = RequiredCapabilitiesExtension::new(
        &[ExtensionType::Unknown(GROUP_METADATA_EXTENSION)],
        &[],
        &[],
    );
    Extensions::single(Extension::RequiredCapabilities(capabilities)).map_err(super::mls)
}

/// Bound one metadata payload, including its member list, before parsing or committing it.
pub const MAX_GROUP_METADATA_BYTES: usize = 256 * 1024;

/// Validate and encode metadata for `expected_group` at `expected_epoch`.
///
/// # Errors
/// Returns [`Error::Metadata`] for malformed, stale, oversized or unauthorized data.
pub(crate) fn validate_metadata(
    metadata: &GroupMetadata,
    expected_epoch: u64,
    expected_group: &[u8],
) -> Result<Vec<u8>, Error> {
    if metadata.group_id != expected_group || metadata.epoch != expected_epoch {
        return Err(Error::Metadata("group or epoch mismatch"));
    }
    if !valid_group_properties(metadata) {
        return Err(Error::Metadata("invalid group properties"));
    }
    let mut peers: HashSet<String> = HashSet::new();
    let mut owners = 0u32;
    let mut active = 0u32;
    for member in &metadata.members {
        if !valid_member(member, &mut peers) {
            return Err(Error::Metadata("invalid group member"));
        }
        if member.role == i32::from(GroupRole::Owner)
            && member.state == i32::from(GroupState::Member)
        {
            owners = owners.saturating_add(1);
        }
        if matches!(
            member.state,
            value if value == i32::from(GroupState::Invited)
                || value == i32::from(GroupState::Member)
                || value == i32::from(GroupState::AwaitingApproval)
        ) {
            active = active.saturating_add(1);
        }
    }
    if owners != 1 || active > MAX_GROUP_MEMBERS {
        return Err(Error::Metadata("invalid owner or member limit"));
    }
    let bytes = metadata.encode_to_vec();
    if bytes.len() > MAX_GROUP_METADATA_BYTES {
        return Err(Error::Metadata("payload too large"));
    }
    Ok(bytes)
}

fn valid_group_properties(metadata: &GroupMetadata) -> bool {
    metadata.name.len() <= 64
        && metadata.description.len() <= 1024
        && metadata.permissions & !GROUP_PERMISSIONS_MASK == 0
        && metadata
            .avatar
            .as_ref()
            .is_none_or(|blob| !blob.is_empty() && blob.len() <= 2048)
        && metadata.pinned_author.is_some() == metadata.pinned_message.is_some()
}

fn valid_member(member: &GroupMemberMetadata, peers: &mut HashSet<String>) -> bool {
    !member.peer_id.is_empty()
        && member.peer_id.len() <= 64
        && member.added_by.as_ref().is_none_or(|id| id.len() <= 64)
        && member.via_link.as_ref().is_none_or(|id| id.len() == 16)
        && GroupRole::try_from(member.role).is_ok()
        && GroupState::try_from(member.state).is_ok()
        && GroupSource::try_from(member.source).is_ok()
        && (member.source == i32::from(GroupSource::AddedByMember)) == member.via_link.is_none()
        && peers.insert(member.peer_id.clone())
}

#[derive(Clone, PartialEq, Message)]
pub struct GroupMetadata {
    #[prost(bytes = "vec", tag = "1")]
    pub group_id: Vec<u8>,
    #[prost(uint64, tag = "2")]
    pub epoch: u64,
    #[prost(string, tag = "3")]
    pub name: String,
    #[prost(string, tag = "4")]
    pub description: String,
    #[prost(uint32, tag = "5")]
    pub permissions: u32,
    #[prost(message, repeated, tag = "6")]
    pub members: Vec<GroupMemberMetadata>,
    #[prost(bytes = "vec", optional, tag = "7")]
    pub avatar: Option<Vec<u8>>,
    #[prost(string, optional, tag = "8")]
    pub pinned_author: Option<String>,
    #[prost(bytes = "vec", optional, tag = "9")]
    pub pinned_message: Option<Vec<u8>>,
}

#[derive(Clone, PartialEq, Message)]
pub struct GroupMemberMetadata {
    #[prost(string, tag = "1")]
    pub peer_id: String,
    #[prost(enumeration = "GroupRole", tag = "2")]
    pub role: i32,
    #[prost(enumeration = "GroupState", tag = "3")]
    pub state: i32,
    #[prost(enumeration = "GroupSource", tag = "4")]
    pub source: i32,
    #[prost(string, optional, tag = "5")]
    pub added_by: Option<String>,
    #[prost(bytes = "vec", optional, tag = "6")]
    pub via_link: Option<Vec<u8>>,
    #[prost(uint64, tag = "7")]
    pub since_epoch: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, prost::Enumeration)]
#[repr(i32)]
pub enum GroupState {
    Invited = 1,
    Member = 2,
    Left = 3,
    Removed = 4,
    AwaitingApproval = 5,
    Banned = 6,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, prost::Enumeration)]
#[repr(i32)]
pub enum GroupRole {
    Owner = 1,
    Admin = 2,
    Member = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, prost::Enumeration)]
#[repr(i32)]
pub enum GroupSource {
    AddedByMember = 1,
    JoinedThroughLink = 2,
}
