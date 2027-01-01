use crate::{ChatMessage, CoreError, IdentityKey};
use dyapp_client::store::groups::GroupMention;
use dyapp_client::store::Store;
use std::sync::Arc;

fn failed(error: impl std::fmt::Display) -> CoreError {
    CoreError::Failed(error.to_string())
}

/// System event kinds with a stable projection; future kinds stay neutral.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum GroupEventKind {
    /// Group creation.
    Created,
    /// Member added by owner/admin.
    MemberAdded,
    /// Member removed by owner/admin.
    MemberRemoved,
    /// Member banned by owner.
    MemberBanned,
    /// Unknown future event kind.
    Neutral(u8),
}

/// One system event in `(after_arrival, event_order)` order.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct GroupSystemEvent {
    /// Projected event kind.
    pub kind: GroupEventKind,
    /// Verified Commit sender.
    pub actor: String,
    /// Affected member, when present.
    pub target: Option<String>,
    /// Metadata epoch.
    pub epoch: u64,
    /// Stable insertion order.
    pub event_order: i64,
    /// Last preceding message arrival.
    pub after_arrival: u64,
    /// Event timestamp in milliseconds.
    pub at_ms: i64,
    /// Optional bounded event detail.
    pub detail: Option<Vec<u8>>,
}

/// One mention and its explicit unread state.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct GroupMentionView {
    /// Mention author's Peer ID.
    pub author: String,
    /// Logical 16-byte message ID.
    pub message_id: Vec<u8>,
    /// Whether the mention remains unread.
    pub unread: bool,
}

/// Shared membership state of a group or member.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum GroupState {
    /// Invited but not joined.
    Invited,
    /// Current member.
    Member,
    /// Left voluntarily.
    Left,
    /// Removed and allowed to return.
    Removed,
    /// Waiting for admission approval.
    AwaitingApproval,
    /// Banned and unable to return.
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

/// Role granted by the current group metadata.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum GroupRole {
    /// Sole group owner.
    Owner,
    /// Owner/admin or member according to the role matrix.
    Admin,
    /// Ordinary member.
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

impl From<GroupRole> for dyapp_messaging::mls::GroupRole {
    fn from(value: GroupRole) -> Self {
        match value {
            GroupRole::Owner => Self::Owner,
            GroupRole::Admin => Self::Admin,
            GroupRole::Member => Self::Member,
        }
    }
}

/// Admission source recorded for a member.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum GroupSource {
    /// Added directly by an owner/admin.
    AddedByMember,
    /// Joined through an invite link.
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

/// Authoritative group properties and local flags.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct GroupView {
    /// `OpenMLS` group identifier.
    pub group_id: Vec<u8>,
    /// Local membership state.
    pub state: GroupState,
    /// Current metadata epoch.
    pub epoch: u64,
    /// Group name.
    pub name: String,
    /// Group description.
    pub description: String,
    /// Optional bounded avatar descriptor.
    pub avatar: Option<Vec<u8>>,
    /// Optional pinned-message author.
    pub pinned_author: Option<String>,
    /// Optional 16-byte pinned message ID.
    pub pinned_message: Option<Vec<u8>>,
    /// Approved permission bitmask.
    pub permissions: u32,
    /// Local mute flag.
    pub muted: bool,
    /// Local favorite flag.
    pub favorite: bool,
}

impl From<dyapp_client::store::groups::Group> for GroupView {
    fn from(value: dyapp_client::store::groups::Group) -> Self {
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

/// One member's authoritative role, state and card.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct GroupMemberView {
    /// Member identity Peer ID.
    pub peer_id: String,
    /// Current role.
    pub role: GroupRole,
    /// Current membership state.
    pub state: GroupState,
    /// Admission source.
    pub source: GroupSource,
    /// Adding owner/admin, when recorded.
    pub added_by: Option<String>,
    /// Invite link ID used for admission.
    pub via_link: Option<Vec<u8>>,
    /// Epoch when the current membership began.
    pub since_epoch: u64,
    /// Optional group-specific display name.
    pub display_name: Option<String>,
    /// Optional bounded group-specific photo descriptor.
    pub photo: Option<Vec<u8>>,
}

impl From<dyapp_client::store::groups::GroupMember> for GroupMemberView {
    fn from(value: dyapp_client::store::groups::GroupMember) -> Self {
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

/// One device mailbox and `KeyPackage` offered for group admission.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct GroupMemberInput {
    /// Destination device mailbox, exactly 32 bytes.
    pub mailbox: Vec<u8>,
    /// Encoded MLS `KeyPackage` verified against the member profile.
    pub key_package: Vec<u8>,
}

/// A durable prepared write whose signed bytes remain inside the Rust outbox.
#[derive(uniffi::Object)]
pub struct GroupWrite {
    pub(crate) write: dyapp_client::PreparedEnvelope,
}

impl GroupWrite {
    pub(crate) fn new(write: dyapp_client::PreparedEnvelope) -> Arc<Self> {
        Arc::new(Self { write })
    }

    #[cfg(test)]
    pub(crate) fn ciphertext(&self) -> Vec<u8> {
        use prost::Message as _;

        let record = dyapp_identity::SignedRecord::decode(self.write.as_bytes()).unwrap();
        dyapp_p2p_net::proto::Envelope::decode(record.payload.as_slice())
            .unwrap()
            .ciphertext
    }
}

#[uniffi::export]
impl GroupWrite {
    /// Destination device mailbox.
    #[must_use]
    pub fn mailbox(&self) -> Vec<u8> {
        self.write.mailbox().to_vec()
    }

    /// Stable 16-byte envelope ID used for idempotent retry.
    #[must_use]
    pub fn id(&self) -> Vec<u8> {
        self.write.id().to_vec()
    }
}

/// A created group and its personal-mailbox Welcome/metadata writes.
#[derive(uniffi::Record)]
pub struct GroupCreation {
    /// `OpenMLS` group identifier.
    pub group_id: Vec<u8>,
    /// Durable prepared writes, without exposed signed bytes or write tokens.
    pub writes: Vec<Arc<GroupWrite>>,
}

/// Read and update the group system feed without opening an MLS session.
#[derive(uniffi::Object)]
pub struct GroupFeed {
    dir: String,
}

#[uniffi::export]
impl GroupFeed {
    /// Open the projection over the profile's client database.
    #[must_use]
    #[uniffi::constructor]
    pub fn new(dir: String) -> Arc<Self> {
        Arc::new(Self { dir })
    }

    /// Read system events in deterministic feed order.
    ///
    /// # Errors
    /// Returns storage or corrupt-state errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn events(
        &self,
        key: Arc<IdentityKey>,
        group_id: Vec<u8>,
    ) -> Result<Vec<GroupSystemEvent>, CoreError> {
        let store = Store::open(
            &std::path::Path::new(&self.dir).join("client.db"),
            &key.identity,
        )
        .map_err(failed)?;
        let events = store.group_events(&group_id).map_err(failed)?;
        Ok(events
            .into_iter()
            .map(|event| GroupSystemEvent {
                kind: match event.kind {
                    1 => GroupEventKind::Created,
                    2 => GroupEventKind::MemberAdded,
                    3 => GroupEventKind::MemberRemoved,
                    4 => GroupEventKind::MemberBanned,
                    other => GroupEventKind::Neutral(other),
                },
                actor: event.actor,
                target: event.target,
                epoch: event.epoch,
                event_order: event.event_order,
                after_arrival: event.after_arrival,
                at_ms: event.at_ms,
                detail: event.detail,
            })
            .collect())
    }

    /// Read current text messages in the shared arrival order.
    ///
    /// # Errors
    /// Returns storage or corrupt-state errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn messages(
        &self,
        key: Arc<IdentityKey>,
        group_id: Vec<u8>,
    ) -> Result<Vec<ChatMessage>, CoreError> {
        let store = Store::open(
            &std::path::Path::new(&self.dir).join("client.db"),
            &key.identity,
        )
        .map_err(failed)?;
        let mut messages = store
            .current_group_messages(&group_id)
            .map_err(failed)?
            .into_iter()
            .map(|(message, _)| ChatMessage::from(message))
            .collect::<Vec<_>>();
        crate::chats::project_reactions(&store, &mut messages)?;
        Ok(messages)
    }

    /// Clear only one standalone group's reaction unread flags.
    ///
    /// # Errors
    /// Returns validation, storage or count conversion errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn mark_reactions_read(
        &self,
        key: Arc<IdentityKey>,
        group_id: Vec<u8>,
    ) -> Result<u64, CoreError> {
        let mut store = Store::open(
            &std::path::Path::new(&self.dir).join("client.db"),
            &key.identity,
        )
        .map_err(failed)?;
        let marked = store.mark_group_reactions_read(&group_id).map_err(failed)?;
        u64::try_from(marked).map_err(|_| CoreError::Failed("reaction read count".into()))
    }

    /// Read mentions in author/message order.
    ///
    /// # Errors
    /// Returns storage or corrupt-state errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn mentions(
        &self,
        key: Arc<IdentityKey>,
        group_id: Vec<u8>,
    ) -> Result<Vec<GroupMentionView>, CoreError> {
        let store = Store::open(
            &std::path::Path::new(&self.dir).join("client.db"),
            &key.identity,
        )
        .map_err(failed)?;
        let mentions = store.group_mentions(&group_id).map_err(failed)?;
        Ok(mentions
            .into_iter()
            .map(|mention| GroupMentionView {
                author: mention.author,
                message_id: mention.message_id.to_vec(),
                unread: mention.unread,
            })
            .collect())
    }

    /// Set one mention's unread state.
    ///
    /// # Errors
    /// Returns validation or storage errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn set_mention_unread(
        &self,
        key: Arc<IdentityKey>,
        group_id: Vec<u8>,
        author: String,
        message_id: Vec<u8>,
        unread: bool,
    ) -> Result<(), CoreError> {
        let store = Store::open(
            &std::path::Path::new(&self.dir).join("client.db"),
            &key.identity,
        )
        .map_err(failed)?;
        let message_id = message_id
            .try_into()
            .map_err(|_| CoreError::Failed("message ID must be 16 bytes".into()))?;
        store
            .save_group_mention(&GroupMention {
                group_id,
                author,
                message_id,
                unread,
            })
            .map_err(failed)
    }

    /// Clear only system events and mentions of one group.
    ///
    /// # Errors
    /// Returns conversion or storage errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn clear(&self, key: Arc<IdentityKey>, group_id: Vec<u8>) -> Result<u64, CoreError> {
        let store = Store::open(
            &std::path::Path::new(&self.dir).join("client.db"),
            &key.identity,
        )
        .map_err(failed)?;
        store.clear_group_feed(&group_id).map_err(failed)
    }
}

#[cfg(test)]
mod tests;
