//! Group history with arrival ordering for the shared system feed.

use super::{
    collect_bounded, quota, ChatMessage, CurrentMessage, DeliveryState, Error, MessageKey, Store,
    Timestamp,
};

type GroupMessageRow = (
    Vec<u8>,
    String,
    Vec<u8>,
    Option<Vec<u8>>,
    i64,
    i64,
    Option<i64>,
    i64,
    Option<i64>,
    i64,
    i64,
);

impl Store {
    fn decode_group_message(&self, stored: GroupMessageRow) -> Result<(ChatMessage, u64), Error> {
        let (
            group,
            author,
            id,
            text,
            edited,
            deleted,
            original_hlc,
            unread,
            delivery,
            forwarded,
            arrival_order,
        ) = stored;
        if author.is_empty() {
            return Err(Error::InboxConflict);
        }
        let delivery = DeliveryState::from_stored(delivery)?;
        if author != self.owner_peer_id && delivery.is_some() {
            return Err(Error::InboxConflict);
        }
        let id = id.try_into().map_err(|_| Error::InboxConflict)?;
        let current = CurrentMessage::from_stored(text, edited, deleted)?;
        let original_hlc = original_hlc
            .map(|value| {
                u64::try_from(value)
                    .map(Timestamp::from)
                    .map_err(|_| Error::InboxConflict)
            })
            .transpose()?;
        let unread = match unread {
            0 => false,
            1 => true,
            _ => return Err(Error::InboxConflict),
        };
        let arrival_order = u64::try_from(arrival_order).map_err(|_| Error::InboxConflict)?;
        Ok((
            ChatMessage {
                key: MessageKey { group, author, id },
                current,
                original_hlc,
                unread,
                forwarded: forwarded == 1,
                delivery,
            },
            arrival_order,
        ))
    }

    /// Read one group's texts and deletion placeholders with their arrival order.
    ///
    /// # Errors
    /// Returns an error if `group_id` is empty, database querying or stored metadata is invalid.
    pub fn current_group_messages(
        &self,
        group_id: &[u8],
    ) -> Result<Vec<(ChatMessage, u64)>, Error> {
        if group_id.is_empty() {
            return Err(Error::InboxConflict);
        }
        let mut query = self.db.prepare(
            "SELECT `group_id`, `author`, `message_id`, `text`, `edited`, `deleted`, `original_hlc`, `unread`, `delivery_state`, `forwarded`, `arrival_order`
             FROM `chat_messages` WHERE `group_id` = ?1
             ORDER BY (`original_hlc` IS NOT NULL),
                      CASE WHEN `original_hlc` IS NULL THEN `arrival_order` END,
                      `original_hlc`, `author`, `message_id`, `group_id`",
        )?;
        let rows = query.query_map([group_id], |row| {
            Ok((
                row.get::<_, Vec<u8>>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Vec<u8>>(2)?,
                row.get::<_, Option<Vec<u8>>>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, Option<i64>>(6)?,
                row.get::<_, i64>(7)?,
                row.get::<_, Option<i64>>(8)?,
                row.get::<_, i64>(9)?,
                row.get::<_, i64>(10)?,
            ))
        })?;
        collect_bounded(
            rows.map(|row| self.decode_group_message(row?)),
            quota::MAX_CONTACT_RESULTS,
        )
    }
}
