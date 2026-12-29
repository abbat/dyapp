use crate::{CoreError, IdentityKey};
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
