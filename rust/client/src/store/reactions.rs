//! Storage for message reactions and recently used emoji.

use super::likes::{load_hlc, save_hlc};
use super::messages::MessageKey;
use super::{collect_bounded, Error, Store, MAX_RESULT_ROWS};
use crate::chat::reaction::{Reaction, EMOJI};
use crate::PreparedEnvelope;
use dyapp_identity::sha256;
use dyapp_messaging::hlc::{HybridClock, Timestamp};
use rusqlite::{params, OptionalExtension, Transaction};
use std::collections::BTreeMap;

pub(super) const SCHEMA: &str = r"
CREATE TABLE `chat_reactions` (
    `group_id` BLOB NOT NULL CHECK (length(`group_id`) > 0),
    `author` TEXT NOT NULL CHECK (length(`author`) > 0),
    `message_id` BLOB NOT NULL CHECK (length(`message_id`) = 16),
    `reactor` TEXT NOT NULL CHECK (length(`reactor`) > 0),
    `emoji` TEXT NOT NULL CHECK (length(CAST(`emoji` AS BLOB)) BETWEEN 1 AND 64),
    `hlc` INTEGER NOT NULL CHECK (`hlc` >= 0),
    `device` BLOB NOT NULL CHECK (length(`device`) = 32),
    `operation_id` BLOB NOT NULL CHECK (length(`operation_id`) = 16),
    `removed` INTEGER NOT NULL CHECK (`removed` IN (0, 1)),
    `unread` INTEGER NOT NULL DEFAULT 0 CHECK (`unread` IN (0, 1)),
    `delivery_generation` BLOB CHECK (`delivery_generation` IS NULL OR length(`delivery_generation`) = 16),
    `delivery_state` INTEGER CHECK (`delivery_state` IS NULL OR `delivery_state` IN (0, 1, 2)),
    CHECK ((`delivery_generation` IS NULL) = (`delivery_state` IS NULL)),
    PRIMARY KEY (`group_id`, `author`, `message_id`, `reactor`, `emoji`)
) STRICT;
CREATE TABLE `reaction_recents` (
    `emoji` TEXT PRIMARY KEY CHECK (length(CAST(`emoji` AS BLOB)) BETWEEN 1 AND 64),
    `used_hlc` INTEGER NOT NULL CHECK (`used_hlc` >= 0)
) STRICT;
CREATE TRIGGER `chat_reactions_target_insert` BEFORE INSERT ON `chat_reactions`
WHEN NOT EXISTS (SELECT 1 FROM `chat_messages` WHERE `group_id` = `NEW`.`group_id` AND `author` = `NEW`.`author` AND `message_id` = `NEW`.`message_id` AND `deleted` = 0)
     AND NOT EXISTS (SELECT 1 FROM `chat_attachments` WHERE `group_id` = `NEW`.`group_id` AND `author` = `NEW`.`author` AND `message_id` = `NEW`.`message_id`)
BEGIN
    SELECT RAISE(ABORT, 'missing reaction target');
END;
CREATE TRIGGER `chat_reactions_target_update` BEFORE UPDATE OF `group_id`, `author`, `message_id` ON `chat_reactions`
WHEN NOT EXISTS (SELECT 1 FROM `chat_messages` WHERE `group_id` = `NEW`.`group_id` AND `author` = `NEW`.`author` AND `message_id` = `NEW`.`message_id` AND `deleted` = 0)
     AND NOT EXISTS (SELECT 1 FROM `chat_attachments` WHERE `group_id` = `NEW`.`group_id` AND `author` = `NEW`.`author` AND `message_id` = `NEW`.`message_id`)
BEGIN
    SELECT RAISE(ABORT, 'missing reaction target');
END;
CREATE TRIGGER `chat_reactions_cleared` AFTER INSERT ON `chat_cleared`
BEGIN
    DELETE FROM `chat_reactions` WHERE `group_id` = `NEW`.`group_id` AND `author` = `NEW`.`author` AND `message_id` = `NEW`.`message_id`;
END;
CREATE TRIGGER `chat_reactions_text_deleted` AFTER UPDATE OF `deleted` ON `chat_messages` WHEN `NEW`.`deleted` = 1
BEGIN
    DELETE FROM `chat_reactions` WHERE `group_id` = `NEW`.`group_id` AND `author` = `NEW`.`author` AND `message_id` = `NEW`.`message_id`;
END;
CREATE TRIGGER `chat_reactions_media_deleted` AFTER DELETE ON `chat_attachments`
BEGIN
    DELETE FROM `chat_reactions` WHERE `group_id` = `OLD`.`group_id` AND `author` = `OLD`.`author` AND `message_id` = `OLD`.`message_id`;
END;
CREATE TRIGGER `chat_reactions_text_removed` AFTER DELETE ON `chat_messages`
BEGIN
    DELETE FROM `chat_reactions` WHERE `group_id` = `OLD`.`group_id` AND `author` = `OLD`.`author` AND `message_id` = `OLD`.`message_id`;
END;
";

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
/// Aggregated current reactions for one message and emoji.
pub struct ReactionView {
    /// Target message ID.
    pub message_id: [u8; 16],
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

#[derive(Clone, Debug, PartialEq, Eq)]
/// Newest reaction preview and its delivery/read markers for a chat row.
pub struct ReactionPreview {
    /// Displayed reaction emoji.
    pub emoji: String,
    /// Wall timestamp of the newest operation.
    pub sent_at_ms: u64,
    /// Whether this operation is unread on this device.
    pub unread: bool,
    /// Whether a local operation is still awaiting delivery.
    pub pending: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TargetState {
    Present,
    Missing,
    Deleted,
}

fn target_key(reaction: &Reaction) -> MessageKey {
    MessageKey {
        group: reaction.group_id.to_vec(),
        author: reaction.author.clone(),
        id: reaction.message_id,
    }
}

fn target_state(tx: &Transaction<'_>, key: &MessageKey) -> Result<TargetState, Error> {
    let cleared = tx
        .query_row(
            "SELECT 1 FROM `chat_cleared` WHERE `group_id` = ?1 AND `author` = ?2 AND `message_id` = ?3",
            params![&key.group, &key.author, key.id.as_slice()],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
        .is_some();
    if cleared {
        return Ok(TargetState::Deleted);
    }
    let deleted = tx
        .query_row(
            "SELECT `deleted` FROM `chat_messages` WHERE `group_id` = ?1 AND `author` = ?2 AND `message_id` = ?3",
            params![&key.group, &key.author, key.id.as_slice()],
            |row| row.get::<_, i64>(0),
        )
        .optional()?;
    match deleted {
        Some(0) => return Ok(TargetState::Present),
        Some(1) => return Ok(TargetState::Deleted),
        Some(_) => return Err(Error::InboxConflict),
        None => {}
    }
    let attachment = tx
        .query_row(
            "SELECT 1 FROM `chat_attachments` WHERE `group_id` = ?1 AND `author` = ?2 AND `message_id` = ?3",
            params![&key.group, &key.author, key.id.as_slice()],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
        .is_some();
    Ok(if attachment {
        TargetState::Present
    } else {
        TargetState::Missing
    })
}

fn stage_operation(
    tx: &Transaction<'_>,
    key: &MessageKey,
    reaction: &Reaction,
    digest: &[u8; 32],
    encoded: &[u8],
    pending: bool,
) -> Result<bool, Error> {
    let inserted = tx.execute(
        "INSERT INTO `chat_operations` (`group_id`, `author`, `operation_id`, `target_id`, `device`, `digest`, `hlc`, `pending`, `pending_text`)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT (`group_id`, `author`, `operation_id`) DO NOTHING",
        params![
            &key.group,
            &key.author,
            reaction.operation_id.as_slice(),
            reaction.message_id.as_slice(),
            reaction.device.as_slice(),
            digest.as_slice(),
            i64::try_from(reaction.hlc).map_err(|_| Error::ClockRange)?,
            i64::from(pending),
            pending.then_some(encoded)
        ],
    )?;
    if inserted != 0 {
        return Ok(true);
    }
    let same: bool = tx.query_row(
        "SELECT `target_id` = ?4 AND `device` = ?5 AND `digest` = ?6
         FROM `chat_operations` WHERE `group_id` = ?1 AND `author` = ?2 AND `operation_id` = ?3",
        params![
            &key.group,
            &key.author,
            reaction.operation_id.as_slice(),
            reaction.message_id.as_slice(),
            reaction.device.as_slice(),
            digest.as_slice()
        ],
        |row| row.get(0),
    )?;
    if same {
        Ok(false)
    } else {
        Err(Error::InboxConflict)
    }
}

fn write_current(
    tx: &Transaction<'_>,
    owner: &str,
    key: &MessageKey,
    reaction: &Reaction,
    local: bool,
    next_hlc: i64,
) -> Result<(), Error> {
    let unread =
        !local && !reaction.removed && reaction.reactor != owner && reaction.author == owner;
    let delivery_generation = local.then_some(reaction.operation_id.as_slice());
    let delivery_state = local.then_some(0);
    tx.execute(
        "INSERT INTO `chat_reactions`
         (`group_id`, `author`, `message_id`, `reactor`, `emoji`, `hlc`, `device`, `operation_id`, `removed`, `unread`, `delivery_generation`, `delivery_state`)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
         ON CONFLICT (`group_id`, `author`, `message_id`, `reactor`, `emoji`) DO UPDATE SET
         `hlc` = `excluded`.`hlc`, `device` = `excluded`.`device`,
         `operation_id` = `excluded`.`operation_id`, `removed` = `excluded`.`removed`,
         `unread` = `excluded`.`unread`, `delivery_generation` = `excluded`.`delivery_generation`,
         `delivery_state` = `excluded`.`delivery_state`",
        params![
            &key.group,
            &key.author,
            key.id.as_slice(),
            &reaction.reactor,
            &reaction.emoji,
            next_hlc,
            reaction.device.as_slice(),
            reaction.operation_id.as_slice(),
            i64::from(reaction.removed),
            i64::from(unread),
            delivery_generation,
            delivery_state,
        ],
    )?;
    if local && !reaction.removed {
        tx.execute(
            "INSERT INTO `reaction_recents` (`emoji`, `used_hlc`) VALUES (?1, ?2)
             ON CONFLICT (`emoji`) DO UPDATE SET `used_hlc` = `excluded`.`used_hlc`",
            params![&reaction.emoji, next_hlc],
        )?;
    }
    Ok(())
}

fn apply_current(
    tx: &Transaction<'_>,
    owner: &str,
    key: &MessageKey,
    reaction: &Reaction,
    local: bool,
) -> Result<bool, Error> {
    let current = tx
        .query_row(
            "SELECT `hlc`, `device`, `operation_id` FROM `chat_reactions`
             WHERE `group_id` = ?1 AND `author` = ?2 AND `message_id` = ?3 AND `reactor` = ?4 AND `emoji` = ?5",
            params![&key.group, &key.author, key.id.as_slice(), &reaction.reactor, &reaction.emoji],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, Vec<u8>>(1)?,
                    row.get::<_, Vec<u8>>(2)?,
                ))
            },
        )
        .optional()?;
    let next_hlc = i64::try_from(reaction.hlc).map_err(|_| Error::ClockRange)?;
    if current.as_ref().is_some_and(|(hlc, device, operation)| {
        (
            next_hlc,
            reaction.device.as_slice(),
            reaction.operation_id.as_slice(),
        ) <= (*hlc, device.as_slice(), operation.as_slice())
    }) {
        return Ok(false);
    }
    write_current(tx, owner, key, reaction, local, next_hlc)?;
    Ok(true)
}

fn observe_reaction_clock(
    tx: &Transaction<'_>,
    reaction: &Reaction,
    local: bool,
    wall_ms: u64,
) -> Result<(), Error> {
    let clock = HybridClock::resume(load_hlc(tx)?);
    let observed = if local {
        let next = clock.now_at(wall_ms);
        if next != Timestamp::from(reaction.hlc) {
            return Err(Error::InboxConflict);
        }
        next
    } else {
        clock.observe_at(Timestamp::from(reaction.hlc), wall_ms)?
    };
    save_hlc(tx, observed)
}

fn apply_reaction_tx(
    tx: &Transaction<'_>,
    owner: &str,
    key: &MessageKey,
    reaction: &Reaction,
    local: bool,
    wall_ms: u64,
) -> Result<bool, Error> {
    let encoded = reaction.encode().map_err(|_| Error::InboxConflict)?;
    if target_key(reaction) != *key {
        return Err(Error::InboxConflict);
    }
    observe_reaction_clock(tx, reaction, local, wall_ms)?;
    match target_state(tx, key)? {
        TargetState::Deleted => return Ok(false),
        TargetState::Missing if local => return Err(Error::InboxConflict),
        TargetState::Missing => {
            let pending: i64 = tx.query_row(
                "SELECT COUNT(*) FROM `chat_operations` WHERE `pending` = 1",
                [],
                |row| row.get(0),
            )?;
            if pending >= 64 {
                return Err(Error::InboxConflict);
            }
            let digest = sha256(&encoded);
            let mut pending_body = Vec::with_capacity(encoded.len().saturating_add(1));
            pending_body.push(17);
            pending_body.extend_from_slice(&encoded);
            return stage_operation(tx, key, reaction, &digest, &pending_body, true);
        }
        TargetState::Present => {}
    }
    let digest = sha256(&encoded);
    stage_operation(tx, key, reaction, &digest, &encoded, false)?;
    apply_current(tx, owner, key, reaction, local)
}

fn pending_reaction(body: &[u8], operation: &[u8], key: &MessageKey) -> Result<Reaction, Error> {
    let reaction = Reaction::decode(body.get(1..).ok_or(Error::InboxConflict)?)
        .map_err(|_| Error::InboxConflict)?;
    if target_key(&reaction) != *key || reaction.operation_id.as_slice() != operation {
        return Err(Error::InboxConflict);
    }
    Ok(reaction)
}

pub(super) fn resolve_pending(tx: &Transaction<'_>, key: &MessageKey) -> Result<(), Error> {
    let mut statement = tx.prepare(
        "SELECT `operation_id`, `pending_text` FROM `chat_operations`
         WHERE `group_id` = ?1 AND `author` = ?2 AND `target_id` = ?3 AND `pending` = 1
         ORDER BY `hlc`, `device`, `operation_id`",
    )?;
    let rows = statement.query_map(params![&key.group, &key.author, key.id.as_slice()], |row| {
        Ok((row.get::<_, Vec<u8>>(0)?, row.get::<_, Vec<u8>>(1)?))
    })?;
    for row in rows {
        let (operation, body) = row?;
        if body.first() != Some(&17) {
            continue;
        }
        let reaction = pending_reaction(&body, &operation, key)?;
        let owner: String = tx.query_row(
            "SELECT `peer_id` FROM `profile_binding` WHERE `slot` = 1",
            [],
            |row| row.get(0),
        )?;
        apply_reaction_tx(tx, &owner, key, &reaction, false, 0)?;
        tx.execute(
            "UPDATE `chat_operations` SET `pending` = 0, `pending_text` = NULL
             WHERE `group_id` = ?1 AND `author` = ?2 AND `operation_id` = ?3",
            params![&key.group, &key.author, operation],
        )?;
    }
    Ok(())
}

impl Store {
    /// Commit a verified remote reaction with its sealed MLS snapshot and pending ACK.
    ///
    /// # Errors
    /// Returns clock, input, replay/conflict or database errors.
    pub fn stage_reaction_inbound(
        &mut self,
        sealed_device: &[u8],
        inbox: &super::InboxKey,
        reaction: &Reaction,
        wall_ms: u64,
    ) -> Result<bool, Error> {
        let key = target_key(reaction);
        let owner = self.owner_peer_id.clone();
        self.stage_inbound_with(
            sealed_device,
            inbox,
            super::InboxKind::Message,
            b"",
            None,
            |tx| apply_reaction_tx(tx, &owner, &key, reaction, false, wall_ms).map(|_| ()),
        )
    }

    /// Apply a verified remote reaction with replay, target, early-operation and LWW rules.
    ///
    /// # Errors
    /// Returns clock, input, replay/conflict or database errors.
    pub fn apply_reaction(&mut self, reaction: &Reaction, wall_ms: u64) -> Result<bool, Error> {
        let key = target_key(reaction);
        let owner = self.owner_peer_id.clone();
        let tx = self.db.transaction()?;
        let changed = apply_reaction_tx(&tx, &owner, &key, reaction, false, wall_ms)?;
        tx.commit()?;
        Ok(changed)
    }

    /// Commit a local reaction and its exact outbox writes atomically with the MLS snapshot.
    ///
    /// # Errors
    /// Returns validation, clock, outbox or database errors.
    pub fn stage_reaction(
        &mut self,
        reaction: &Reaction,
        sealed_device: &[u8],
        writes: &[PreparedEnvelope],
        wall_ms: u64,
    ) -> Result<bool, Error> {
        if writes.is_empty() {
            return Err(Error::InboxConflict);
        }
        let key = target_key(reaction);
        let owner = self.owner_peer_id.clone();
        let tx = self.db.transaction()?;
        let changed = apply_reaction_tx(&tx, &owner, &key, reaction, true, wall_ms)?;
        if changed {
            Self::stage_outbound_tx(&tx, None, sealed_device, writes, true)?;
            super::messages::link_outbox(&tx, writes, &key, &reaction.operation_id)?;
        }
        tx.commit()?;
        Ok(changed)
    }

    fn sorted_reaction_views(
        grouped: BTreeMap<([u8; 16], String), ReactionView>,
    ) -> Vec<ReactionView> {
        let mut views = grouped
            .into_values()
            .filter(|view| view.count != 0)
            .collect::<Vec<_>>();
        for view in &mut views {
            view.reactors.sort();
        }
        views.sort_by_key(|view| {
            (
                view.message_id,
                EMOJI
                    .iter()
                    .position(|emoji| *emoji == view.emoji)
                    .unwrap_or(usize::MAX),
            )
        });
        views
    }

    /// Aggregate current reactions for a page of message IDs in one SQL query.
    ///
    /// # Errors
    /// Returns database or bounded-result errors.
    pub fn reactions_for_history(
        &self,
        group_id: &[u8],
        author: &str,
        message_ids: &[[u8; 16]],
    ) -> Result<Vec<ReactionView>, Error> {
        if message_ids.is_empty() {
            return Ok(Vec::new());
        }
        let placeholders = (3..=message_ids.len().saturating_add(2))
            .map(|index| format!("?{index}"))
            .collect::<Vec<_>>()
            .join(",");
        // sql-format: placeholders are computed parameter indices; all runtime values are bound.
        let sql = format!(
            "SELECT `message_id`, `emoji`, `reactor`, `removed`, `unread`, `delivery_state`
             FROM `chat_reactions` WHERE `group_id` = ?1 AND `author` = ?2
             AND `message_id` IN ({placeholders})"
        );
        let mut values: Vec<&dyn rusqlite::ToSql> = vec![&group_id, &author];
        values.extend(message_ids.iter().map(|id| id as &dyn rusqlite::ToSql));
        let mut statement = self.db.prepare(&sql)?;
        let rows = statement.query_map(values.as_slice(), |row| {
            Ok((
                row.get::<_, Vec<u8>>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, Option<i64>>(5)?,
            ))
        })?;
        let owner = self.owner_peer_id.as_str();
        let mut grouped = BTreeMap::new();
        for row in rows {
            let (message, emoji, reactor, removed, unread, delivery) = row?;
            let message_id: [u8; 16] = message.try_into().map_err(|_| Error::InboxConflict)?;
            let view = grouped
                .entry((message_id, emoji.clone()))
                .or_insert_with(|| ReactionView {
                    message_id,
                    emoji,
                    count: 0,
                    mine: false,
                    reactors: Vec::new(),
                    unread: false,
                    pending: false,
                });
            if removed == 0 {
                view.count = view.count.saturating_add(1);
                view.mine |= reactor == owner;
                view.reactors.push(reactor);
            }
            view.unread |= unread != 0;
            view.pending |= delivery == Some(0);
        }
        Ok(Self::sorted_reaction_views(grouped))
    }

    /// Latest reaction for a chat row and the number of unread foreign reactions on own messages.
    ///
    /// # Errors
    /// Returns database errors.
    pub fn reaction_preview(
        &self,
        peer_id: &str,
    ) -> Result<(Option<ReactionPreview>, usize), Error> {
        let mut statement = self.db.prepare(
            "SELECT `r`.`emoji`, `r`.`hlc`, `r`.`unread`, `r`.`delivery_state`
             FROM `chat_reactions` AS `r`
             JOIN `conversation_groups` AS `g` ON `r`.`group_id` = `g`.`group_id`
             WHERE `g`.`peer_id` = ?1 AND `r`.`removed` = 0
             ORDER BY `r`.`hlc` DESC, `r`.`operation_id` DESC LIMIT 1",
        )?;
        let preview = statement
            .query_row([peer_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, Option<i64>>(3)?,
                ))
            })
            .optional()?;
        let preview = preview
            .map(|(emoji, hlc, unread, delivery)| {
                Ok::<ReactionPreview, Error>(ReactionPreview {
                    emoji,
                    sent_at_ms: u64::try_from(hlc)
                        .map(dyapp_messaging::Timestamp::from)
                        .map_err(|_| Error::InboxConflict)?
                        .wall_ms(),
                    unread: unread != 0,
                    pending: delivery == Some(0),
                })
            })
            .transpose()?;
        let count = self.db.query_row(
            "SELECT COUNT(*) FROM `chat_reactions` AS `r`
             JOIN `conversation_groups` AS `g` ON `r`.`group_id` = `g`.`group_id`
             JOIN `chat_messages` AS `m` ON `m`.`group_id` = `r`.`group_id`
              AND `m`.`author` = `r`.`author` AND `m`.`message_id` = `r`.`message_id`
             WHERE `g`.`peer_id` = ?1 AND `r`.`removed` = 0 AND `r`.`unread` = 1
              AND `m`.`author` = ?2",
            [peer_id, &self.owner_peer_id],
            |row| row.get::<_, i64>(0),
        )?;
        Ok((
            preview,
            usize::try_from(count).map_err(|_| Error::InboxConflict)?,
        ))
    }

    /// Recently used emoji in recency and inventory order.
    ///
    /// # Errors
    /// Returns database errors.
    pub fn reaction_recents(&self) -> Result<Vec<String>, Error> {
        let mut statement = self
            .db
            .prepare("SELECT `emoji` FROM `reaction_recents` ORDER BY `used_hlc` DESC, `emoji`")?;
        let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
        collect_bounded(rows, MAX_RESULT_ROWS)
    }

    /// Clear foreign reaction unread flags for one standalone group without sending a receipt.
    ///
    /// # Errors
    /// Returns [`Error::GroupMismatch`] for an unknown group or database errors.
    pub fn mark_group_reactions_read(&mut self, group_id: &[u8]) -> Result<usize, Error> {
        if self.group(group_id)?.is_none() {
            return Err(Error::GroupMismatch);
        }
        let tx = self.db.transaction()?;
        let cleared = tx.execute(
            "UPDATE `chat_reactions` SET `unread` = 0 WHERE `unread` = 1 AND `group_id` = ?1",
            [group_id],
        )?;
        tx.commit()?;
        Ok(cleared)
    }

    /// Number of foreign reactions awaiting the existing chat-read transition.
    ///
    /// # Errors
    /// Returns database errors.
    pub fn unread_reaction_count(&self) -> Result<u64, Error> {
        self.db
            .query_row(
                "SELECT COUNT(*) FROM `chat_reactions` WHERE `unread` = 1",
                [],
                |row| row.get::<_, i64>(0),
            )
            .map_err(Into::into)
            .and_then(|count| u64::try_from(count).map_err(|_| Error::InboxConflict))
    }
}

#[cfg(test)]
mod tests {
    use crate::chat::reaction::Reaction;
    use crate::store::messages::MessageKey;
    use crate::store::Store;
    use dyapp_identity::Identity;
    use dyapp_messaging::hlc::Timestamp;

    fn identity(seed: u8) -> Identity {
        Identity::from_secret(&[seed; 32])
    }

    fn message_key(author: &Identity) -> MessageKey {
        MessageKey {
            group: vec![1; 16],
            author: author.peer_id(),
            id: [2; 16],
        }
    }

    fn standalone_group(id: u8) -> crate::store::groups::Group {
        crate::store::groups::Group {
            group_id: vec![id; 16],
            state: crate::store::groups::GroupState::Member,
            epoch: 0,
            name: "Group".to_owned(),
            description: String::new(),
            avatar: None,
            pinned_author: None,
            pinned_message: None,
            permissions: 0,
            muted: crate::store::groups::LocalValue {
                value: false,
                hlc: 0,
                device: Vec::new(),
            },
            favorite: crate::store::groups::LocalValue {
                value: false,
                hlc: 0,
                device: Vec::new(),
            },
        }
    }

    fn reaction(
        key: &MessageKey,
        reactor: &Identity,
        hlc: u64,
        removed: bool,
        operation: u8,
    ) -> Reaction {
        Reaction {
            group_id: key.group.clone().try_into().unwrap(),
            author: key.author.clone(),
            message_id: key.id,
            operation_id: [operation; 16],
            reactor: reactor.peer_id(),
            device: [9; 32],
            hlc,
            removed,
            emoji: "👍".into(),
        }
    }

    fn open_store(identity: &Identity) -> (dyapp_test_support::TestDir, Store) {
        let dir = dyapp_test_support::test_dir().unwrap();
        let store = Store::open(&dir.path().join("client.db"), identity).unwrap();
        (dir, store)
    }

    fn reaction_delivery(store: &Store, operation_id: &[u8; 16]) -> Option<i64> {
        store
            .db
            .query_row(
                "SELECT `delivery_state` FROM `chat_reactions` WHERE `operation_id` = ?1",
                [operation_id.as_slice()],
                |row| row.get::<_, Option<i64>>(0),
            )
            .unwrap()
    }

    #[test]
    fn out_of_order_tombstones_replay_and_conflicts_converge() {
        let alice = identity(1);
        let bob = identity(2);
        let key = message_key(&alice);
        let (dir, mut store) = open_store(&alice);
        store.record_chat_text(&key, b"text").unwrap();
        let add = reaction(&key, &bob, 5, false, 5);
        assert!(store.apply_reaction(&add, 100).unwrap());
        assert!(!store.apply_reaction(&add, 101).unwrap());
        let older_removal = reaction(&key, &bob, 4, true, 4);
        assert!(!store.apply_reaction(&older_removal, 102).unwrap());
        assert_eq!(store.unread_reaction_count().unwrap(), 1);

        let removal = reaction(&key, &bob, 6, true, 6);
        assert!(store.apply_reaction(&removal, 103).unwrap());
        assert!(!store.apply_reaction(&add, 104).unwrap());
        assert_eq!(
            store
                .reactions_for_history(&key.group, &key.author, &[key.id])
                .unwrap()
                .len(),
            0
        );
        assert_eq!(store.unread_reaction_count().unwrap(), 0);

        let mut conflicting = add.clone();
        conflicting.emoji = "😂".into();
        assert!(store.apply_reaction(&conflicting, 105).is_err());
        drop(store);
        let store = Store::open(&dir.path().join("client.db"), &alice).unwrap();
        assert_eq!(
            store
                .reactions_for_history(&key.group, &key.author, &[key.id])
                .unwrap()
                .len(),
            0
        );
    }

    #[test]
    fn group_read_is_isolated_and_durable_without_outbound_writes() {
        let alice = identity(1);
        let bob = identity(2);
        let mut first = message_key(&alice);
        first.group = vec![1; 16];
        let mut second = message_key(&alice);
        second.group = vec![2; 16];
        let (dir, mut store) = open_store(&alice);
        for id in [1, 2] {
            store.save_group(&standalone_group(id)).unwrap();
        }
        store.record_chat_text(&first, b"first").unwrap();
        store.record_chat_text(&second, b"second").unwrap();
        assert!(store
            .apply_reaction(&reaction(&first, &bob, 5, false, 5), 100)
            .unwrap());
        assert!(store
            .apply_reaction(&reaction(&second, &bob, 6, false, 6), 101)
            .unwrap());
        assert_eq!(store.unread_reaction_count().unwrap(), 2);

        assert_eq!(store.mark_group_reactions_read(&first.group).unwrap(), 1);
        assert_eq!(store.unread_reaction_count().unwrap(), 1);
        assert!(store.due_outbound(i64::MAX).unwrap().is_empty());
        drop(store);

        let mut store = Store::open(&dir.path().join("client.db"), &alice).unwrap();
        let first_view = store
            .reactions_for_history(&first.group, &first.author, &[first.id])
            .unwrap();
        let second_view = store
            .reactions_for_history(&second.group, &second.author, &[second.id])
            .unwrap();
        assert!(!first_view[0].unread);
        assert!(second_view[0].unread);
        assert_eq!(store.mark_group_reactions_read(&second.group).unwrap(), 1);
        assert_eq!(store.unread_reaction_count().unwrap(), 0);
        assert!(matches!(
            store.mark_group_reactions_read(&[9; 16]),
            Err(crate::store::Error::GroupMismatch)
        ));
    }

    #[test]
    fn local_stage_is_durable_and_foreign_unread_uses_existing_read_transition() {
        let alice = identity(1);
        let bob = identity(2);
        let key = message_key(&alice);
        let (_, mut store) = open_store(&alice);
        crate::store::tests::catalog_group(&mut store, &key.group, "peer");
        store.record_chat_text(&key, b"text").unwrap();
        let local = reaction(&key, &alice, Timestamp::new(7, 0).into(), false, 7);
        let write = crate::prepare_put(&[9; 32], b"write".to_vec()).unwrap();
        assert!(store
            .stage_reaction(&local, b"mls", std::slice::from_ref(&write), 7)
            .unwrap());
        assert_eq!(store.due_outbound(i64::MAX).unwrap().len(), 1);
        let views = store
            .reactions_for_history(&key.group, &key.author, &[key.id])
            .unwrap();
        assert_eq!(views.len(), 1);
        assert!(views.first().is_some_and(|view| view.mine && view.pending));
        assert_eq!(store.reaction_recents().unwrap(), vec!["👍"]);

        let foreign = reaction(&key, &bob, 8, false, 8);
        assert!(store.apply_reaction(&foreign, 108).unwrap());
        assert_eq!(store.unread_reaction_count().unwrap(), 1);
        store.mark_chat_read("peer").unwrap();
        assert_eq!(store.unread_reaction_count().unwrap(), 0);
    }

    #[test]
    fn local_delivery_and_aggregation_survive_restart() {
        let alice = identity(1);
        let bob = identity(2);
        let key = message_key(&alice);
        let (dir, mut store) = open_store(&alice);
        crate::store::tests::catalog_group(&mut store, &key.group, "peer");
        store.record_chat_text(&key, b"text").unwrap();
        let local = reaction(&key, &alice, Timestamp::new(7, 0).into(), false, 7);
        let write = crate::prepare_put(&[9; 32], b"write".to_vec()).unwrap();
        assert!(store
            .stage_reaction(&local, b"mls", std::slice::from_ref(&write), 7)
            .unwrap());
        assert!(store
            .apply_reaction(&reaction(&key, &bob, 8, false, 8), 108)
            .unwrap());
        drop(store);

        let mut store = Store::open(&dir.path().join("client.db"), &alice).unwrap();
        let views = store
            .reactions_for_history(&key.group, &key.author, &[key.id])
            .unwrap();
        assert_eq!(views.len(), 1);
        assert_eq!(views[0].count, 2);
        assert!(views[0].mine);
        assert!(views[0].pending);
        assert_eq!(store.reaction_recents().unwrap(), vec!["👍"]);

        store.accepted(&write, 7, "node").unwrap();
        assert_eq!(reaction_delivery(&store, &local.operation_id), Some(1));
        store.receipted(write.mailbox(), &[*write.id()]).unwrap();
        assert_eq!(reaction_delivery(&store, &local.operation_id), Some(2));
        assert!(store.due_outbound(i64::MAX).unwrap().is_empty());
    }

    #[test]
    fn early_operations_resolve_at_target_and_clear_prevents_replay() {
        let alice = identity(1);
        let bob = identity(2);
        let key = message_key(&alice);
        let (_, mut store) = open_store(&alice);
        for index in 0_u64..64 {
            let operation = reaction(
                &key,
                &bob,
                index.saturating_add(1),
                false,
                u8::try_from(index).unwrap(),
            );
            assert!(store
                .apply_reaction(&operation, index.saturating_add(100))
                .unwrap());
        }
        let overflow = reaction(&key, &bob, 65, false, 65);
        assert!(store.apply_reaction(&overflow, 165).is_err());
        store.record_chat_text(&key, b"text").unwrap();
        let pending: i64 = store
            .db
            .query_row(
                "SELECT COUNT(*) FROM `chat_operations` WHERE `pending` = 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(pending, 0);
        let views = store
            .reactions_for_history(&key.group, &key.author, &[key.id])
            .unwrap();
        assert_eq!(views.len(), 1);
        assert_eq!(views[0].count, 1);

        store.clear_chat(&key.group).unwrap();
        assert_eq!(
            store
                .reactions_for_history(&key.group, &key.author, &[key.id])
                .unwrap()
                .len(),
            0
        );
        assert!(!store.apply_reaction(&overflow, 166).unwrap());
    }

    #[test]
    fn reserved_reactions_validate_targets_and_emoji_bytes() {
        let dir = dyapp_test_support::test_dir().unwrap();
        let owner = Identity::from_secret(&[7; 32]);
        let store = Store::open(&dir.path().join("client.db"), &owner).unwrap();
        let db = &store.db;
        db.execute_batch(
            "INSERT INTO `chat_messages`
                 (`group_id`, `author`, `message_id`, `text`, `original_digest`, `edited`, `deleted`)
             VALUES (x'01', 'alice', zeroblob(16), x'01', zeroblob(32), 0, 0)",
        )
        .unwrap();
        let react = |group: &[u8], emoji: &str| {
            db.execute(
                "INSERT INTO `chat_reactions`
                     (`group_id`, `author`, `message_id`, `reactor`, `emoji`, `hlc`, `device`,
                      `operation_id`, `removed`)
                 VALUES (?1, 'alice', zeroblob(16), 'bob', ?2, 1, zeroblob(32), zeroblob(16), 0)",
                rusqlite::params![group, emoji],
            )
        };
        react(&[1], "👍").unwrap();
        react(&[1], &"❤".repeat(12)).unwrap();
        assert!(react(&[1], &"❤".repeat(22)).is_err());
        assert!(react(&[2], "👍").is_err());
        assert_eq!(
            db.execute(
                "UPDATE `chat_reactions` SET `removed` = 1 WHERE `emoji` = ?1",
                ["👍"],
            )
            .unwrap(),
            1
        );
        let count = |sql| db.query_row(sql, [], |row| row.get::<_, i64>(0)).unwrap();
        assert_eq!(count("SELECT count(*) FROM `chat_reactions`"), 2);
        db.execute_batch("UPDATE `chat_messages` SET `deleted` = 1, `text` = NULL")
            .unwrap();
        assert_eq!(count("SELECT count(*) FROM `chat_reactions`"), 0);
    }
}
