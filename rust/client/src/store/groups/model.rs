#![expect(
    missing_docs,
    reason = "typed schema field names mirror docs/design/group-chats.md"
)]

use super::super::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupState {
    Invited,
    Member,
    Left,
    Removed,
    AwaitingApproval,
    Banned,
}

impl GroupState {
    const fn code(self) -> i64 {
        match self {
            Self::Invited => 1,
            Self::Member => 2,
            Self::Left => 3,
            Self::Removed => 4,
            Self::AwaitingApproval => 5,
            Self::Banned => 6,
        }
    }

    fn from_code(value: i64) -> Result<Self, Error> {
        match value {
            1 => Ok(Self::Invited),
            2 => Ok(Self::Member),
            3 => Ok(Self::Left),
            4 => Ok(Self::Removed),
            5 => Ok(Self::AwaitingApproval),
            6 => Ok(Self::Banned),
            _ => Err(Error::InvalidSetting),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupRole {
    Owner,
    Admin,
    Member,
}

impl GroupRole {
    const fn code(self) -> i64 {
        match self {
            Self::Owner => 1,
            Self::Admin => 2,
            Self::Member => 3,
        }
    }

    fn from_code(value: i64) -> Result<Self, Error> {
        match value {
            1 => Ok(Self::Owner),
            2 => Ok(Self::Admin),
            3 => Ok(Self::Member),
            _ => Err(Error::InvalidSetting),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupSource {
    AddedByMember,
    JoinedThroughLink,
}

impl GroupSource {
    const fn code(self) -> i64 {
        match self {
            Self::AddedByMember => 1,
            Self::JoinedThroughLink => 2,
        }
    }

    fn from_code(value: i64) -> Result<Self, Error> {
        match value {
            1 => Ok(Self::AddedByMember),
            2 => Ok(Self::JoinedThroughLink),
            _ => Err(Error::InvalidSetting),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupFlag {
    Muted,
    Favorite,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalValue<T> {
    pub value: T,
    pub hlc: u64,
    pub device: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub group_id: Vec<u8>,
    pub state: GroupState,
    pub epoch: u64,
    pub name: String,
    pub description: String,
    pub avatar: Option<Vec<u8>>,
    pub pinned_author: Option<String>,
    pub pinned_message: Option<[u8; 16]>,
    pub permissions: u32,
    pub muted: LocalValue<bool>,
    pub favorite: LocalValue<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberCard {
    pub display_name: Option<String>,
    pub photo: Option<Vec<u8>>,
    pub operation: Option<[u8; 16]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupMember {
    pub group_id: Vec<u8>,
    pub peer_id: String,
    pub role: GroupRole,
    pub state: GroupState,
    pub source: GroupSource,
    pub added_by: Option<String>,
    pub via_link: Option<[u8; 16]>,
    pub since_epoch: u64,
    pub card: LocalValue<MemberCard>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupLink {
    pub group_id: Vec<u8>,
    pub link_id: [u8; 16],
    pub sealed_secret: Vec<u8>,
    pub created_by: String,
    pub created_epoch: u64,
    pub revoked_epoch: Option<u64>,
    pub expires_at_ms: Option<i64>,
    pub max_uses: Option<u32>,
    pub approval: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupCursor {
    pub group_id: Vec<u8>,
    pub topic: [u8; 32],
    pub node: String,
    pub epoch: u64,
    pub seq: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupMention {
    pub group_id: Vec<u8>,
    pub author: String,
    pub message_id: [u8; 16],
    pub unread: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupEvent {
    pub event_order: i64,
    pub group_id: Vec<u8>,
    pub epoch: u64,
    pub kind: u8,
    pub actor: String,
    pub target: Option<String>,
    pub after_arrival: u64,
    pub at_ms: i64,
    pub detail: Option<Vec<u8>>,
}

pub(crate) fn from_bool(value: i64) -> Result<bool, Error> {
    match value {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(Error::InvalidSetting),
    }
}

pub(crate) fn from_u64(value: i64) -> Result<u64, Error> {
    u64::try_from(value).map_err(|_| Error::ClockRange)
}

pub(crate) fn into_i64(value: u64) -> Result<i64, Error> {
    i64::try_from(value).map_err(|_| Error::ClockRange)
}

fn text(value: &str, maximum: usize) -> Result<(), Error> {
    if value.is_empty() || value.len() > maximum {
        return Err(Error::InvalidSetting);
    }
    Ok(())
}

fn bounded_text(value: &str, maximum: usize) -> Result<(), Error> {
    if value.len() > maximum {
        return Err(Error::InvalidSetting);
    }
    Ok(())
}

fn blob(value: &[u8], maximum: usize) -> Result<(), Error> {
    if value.is_empty() || value.len() > maximum {
        return Err(Error::InvalidSetting);
    }
    Ok(())
}

fn group_id(value: &[u8]) -> Result<(), Error> {
    if value.is_empty() {
        return Err(Error::InvalidSetting);
    }
    Ok(())
}

pub(crate) fn validate_group(group: &Group) -> Result<(), Error> {
    group_id(&group.group_id)?;
    bounded_text(&group.name, 64)?;
    bounded_text(&group.description, 1024)?;
    if let Some(avatar) = &group.avatar {
        blob(avatar, 2048)?;
    }
    if group.pinned_author.is_some() != group.pinned_message.is_some() || group.permissions != 0 {
        return Err(Error::InvalidSetting);
    }
    Ok(())
}

pub(crate) fn validate_member(member: &GroupMember) -> Result<(), Error> {
    group_id(&member.group_id)?;
    text(&member.peer_id, 64)?;
    if let Some(added_by) = &member.added_by {
        text(added_by, 64)?;
    }
    if let Some(name) = &member.card.value.display_name {
        bounded_text(name, 64)?;
    }
    if let Some(photo) = &member.card.value.photo {
        blob(photo, 2048)?;
    }
    if member.source == GroupSource::AddedByMember && member.via_link.is_some() {
        return Err(Error::InvalidSetting);
    }
    if member.source == GroupSource::JoinedThroughLink && member.via_link.is_none() {
        return Err(Error::InvalidSetting);
    }
    Ok(())
}

pub(crate) fn validate_link(link: &GroupLink) -> Result<(), Error> {
    group_id(&link.group_id)?;
    blob(&link.sealed_secret, 256)?;
    text(&link.created_by, 64)?;
    if link.expires_at_ms.is_some_and(|value| value <= 0)
        || link.max_uses.is_some_and(|value| value == 0)
        || link
            .revoked_epoch
            .is_some_and(|value| value < link.created_epoch)
    {
        return Err(Error::InvalidSetting);
    }
    Ok(())
}

pub(crate) fn validate_cursor(cursor: &GroupCursor) -> Result<(), Error> {
    group_id(&cursor.group_id)?;
    text(&cursor.node, 256)
}

pub(crate) fn validate_mention(mention: &GroupMention) -> Result<(), Error> {
    group_id(&mention.group_id)?;
    text(&mention.author, 64)
}

pub(crate) fn validate_event(event: &GroupEvent) -> Result<(), Error> {
    group_id(&event.group_id)?;
    text(&event.actor, 64)?;
    if let Some(target) = &event.target {
        text(target, 64)?;
    }
    if let Some(detail) = &event.detail {
        blob(detail, 1024)?;
    }
    if event.at_ms <= 0 || event.kind == 0 {
        return Err(Error::InvalidSetting);
    }
    Ok(())
}

pub(crate) fn state_from_code(value: i64) -> Result<GroupState, Error> {
    GroupState::from_code(value)
}

pub(crate) fn role_from_code(value: i64) -> Result<GroupRole, Error> {
    GroupRole::from_code(value)
}

pub(crate) fn source_from_code(value: i64) -> Result<GroupSource, Error> {
    GroupSource::from_code(value)
}

pub(crate) const fn state_code(state: GroupState) -> i64 {
    state.code()
}

pub(crate) const fn role_code(role: GroupRole) -> i64 {
    role.code()
}

pub(crate) const fn source_code(source: GroupSource) -> i64 {
    source.code()
}
