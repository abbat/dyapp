//! The local chat projection as records for the app, without internal request IDs.

use super::{ChatListPreview, ChatState};
use dyapp_client::store;
use dyapp_client::store::messages::{self, DeliveryState};

/// The like state with one peer as the screens show it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ChatLikes {
    /// This profile likes the peer: the screen shows Liked.
    pub ours: bool,
    /// Both like each other.
    pub matched: bool,
    /// This profile passes on the peer: search and Liked you hide them; the peer is not told.
    pub passed: bool,
}

/// Status of the current own content; node acceptance alone is not recipient delivery.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ChatDelivery {
    /// Staged here, no node took it yet.
    Pending,
    /// A node took it.
    NodeAccepted,
    /// A device of the peer received it.
    DeviceReceived,
}

impl From<DeliveryState> for ChatDelivery {
    fn from(value: DeliveryState) -> Self {
        match value {
            DeliveryState::Pending => Self::Pending,
            DeliveryState::NodeAccepted => Self::NodeAccepted,
            DeliveryState::DeviceReceived => Self::DeviceReceived,
        }
    }
}

/// Aggregated current reactions for one message and emoji.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ReactionView {
    /// Target message ID.
    pub message_id: Vec<u8>,
    /// Emoji shared by this aggregate.
    pub emoji: String,
    /// Number of active reactions, excluding tombstones.
    pub count: u64,
    /// Whether the local identity has an active reaction.
    pub mine: bool,
    /// Reactor Peer IDs in deterministic order.
    pub reactors: Vec<String>,
    /// Whether this aggregate has an unread foreign reaction.
    pub unread: bool,
    /// Whether a local add or removal is awaiting delivery.
    pub pending: bool,
}

impl From<dyapp_client::store::reactions::ReactionView> for ReactionView {
    fn from(view: dyapp_client::store::reactions::ReactionView) -> Self {
        Self {
            message_id: view.message_id.to_vec(),
            emoji: view.emoji,
            count: view.count,
            mine: view.mine,
            reactors: view.reactors,
            unread: view.unread,
            pending: view.pending,
        }
    }
}

/// Current text or deletion marker, in the Store's pair-wide order.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent edited, deleted, unread and forwarded fields retain the UniFFI record contract"
)]
pub struct ChatMessage {
    /// The MLS group it was sent in.
    pub group_id: Vec<u8>,
    /// The author's peer ID.
    pub author: String,
    /// The 16-byte logical ID that edits and deletions refer to.
    pub id: Vec<u8>,
    /// The current text, absent once deleted.
    pub text: Option<String>,
    /// The author edited it.
    pub edited: bool,
    /// The author deleted it.
    pub deleted: bool,
    /// Received and not yet read here.
    pub unread: bool,
    /// The author forwarded it from another chat.
    pub forwarded: bool,
    /// Delivery of an own message; absent on a received one.
    pub delivery: Option<ChatDelivery>,
    /// The peer's read receipt covers this live own text; set only in [`ChatHistory`].
    pub read: bool,
    /// Original wall time for timed text; legacy text has no timestamp.
    pub sent_at_ms: Option<u64>,
    /// Current reactions for this message, aggregated by the shared store.
    pub reactions: Vec<ReactionView>,
}

impl From<messages::ChatMessage> for ChatMessage {
    fn from(message: messages::ChatMessage) -> Self {
        Self {
            group_id: message.key.group,
            author: message.key.author,
            id: message.key.id.to_vec(),
            text: message
                .current
                .text
                .as_deref()
                .map(dyapp_client::chat_text::display),
            edited: message.current.edited,
            deleted: message.current.deleted,
            unread: message.unread,
            forwarded: message.forwarded,
            delivery: message.delivery.map(Into::into),
            read: false,
            sent_at_ms: message
                .original_hlc
                .map(dyapp_messaging::Timestamp::wall_ms),
            reactions: Vec::new(),
        }
    }
}

type ReactionGroupKey = (Vec<u8>, String);
type ReactionMessageKey = (Vec<u8>, String, Vec<u8>);

/// Read current reactions grouped by exact message key.
pub(crate) fn reaction_targets(
    store: &dyapp_client::store::Store,
    targets: std::collections::BTreeMap<ReactionGroupKey, Vec<Vec<u8>>>,
) -> Result<std::collections::BTreeMap<ReactionMessageKey, Vec<ReactionView>>, crate::CoreError> {
    let mut result = std::collections::BTreeMap::new();
    for ((group, author), ids) in targets {
        let ids = ids
            .into_iter()
            .map(|id| {
                <[u8; 16]>::try_from(id).map_err(|_| crate::chats::failed("invalidMessageId"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        for reaction in store
            .reactions_for_history(&group, &author, &ids)
            .map_err(crate::chats::failed)?
        {
            result
                .entry((group.clone(), author.clone(), reaction.message_id.to_vec()))
                .or_insert_with(Vec::new)
                .push(reaction.into());
        }
    }
    Ok(result)
}

/// Attach the store's current reactions after the text projection is complete.
pub(crate) fn project_reactions(
    store: &dyapp_client::store::Store,
    messages: &mut [ChatMessage],
) -> Result<(), crate::CoreError> {
    let targets = messages
        .iter()
        .map(|message| {
            (
                (message.group_id.clone(), message.author.clone()),
                message.id.clone(),
            )
        })
        .fold(
            std::collections::BTreeMap::new(),
            |mut targets, (key, id)| {
                targets.entry(key).or_insert_with(Vec::new).push(id);
                targets
            },
        );
    let mut reactions = reaction_targets(store, targets)?;
    for message in messages {
        if let Some(views) = reactions.remove(&(
            message.group_id.clone(),
            message.author.clone(),
            message.id.clone(),
        )) {
            message.reactions = views;
        }
    }
    Ok(())
}

/// One Chats list row from this identity's local Store.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ChatRow {
    /// The peer's ID.
    pub peer_id: String,
    /// Where the pair's chat stands.
    pub state: ChatState,
    /// The newest message, absent in a cleared or still empty chat.
    pub last_message: Option<ChatMessage>,
    /// Bounded newest text/media summary, computed once by the common core.
    pub preview: ChatListPreview,
    /// Messages not yet read here.
    pub unread_count: u64,
    /// Whether this profile mutes the peer: no notifications, the chat itself unchanged.
    pub muted: bool,
}

impl ChatRow {
    pub(crate) fn new(row: store::ChatRow, muted: bool) -> Self {
        let preview = dyapp_client::chat_preview::for_row(&row).into();
        Self {
            peer_id: row.peer_id,
            state: row.state.into(),
            last_message: row.last_message.map(Into::into),
            preview,
            unread_count: row.unread_count as u64,
            muted,
        }
    }
}

/// One peer's current conversation, including an empty chat after Clear chat.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ChatHistory {
    /// Where the pair's chat stands.
    pub state: ChatState,
    /// The current messages in the Store's pair-wide order.
    pub messages: Vec<ChatMessage>,
    /// Whether this profile mutes the peer.
    pub muted: bool,
}
