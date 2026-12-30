use super::super::{collect_bounded, Error, Store, MAX_RESULT_ROWS};
use super::model::{
    from_bool, from_u64, into_i64, role_code, role_from_code, source_code, source_from_code,
    state_code, state_from_code, validate_cursor, validate_event, validate_group, validate_link,
    validate_member, validate_mention, Group, GroupCursor, GroupEvent, GroupFlag, GroupLink,
    GroupMember, GroupMention, GroupState, LocalValue, MemberCard,
};
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};

pub(super) fn save_group_on(db: &Connection, group: &Group) -> Result<(), Error> {
    validate_group(group)?;
    db.execute(
        "INSERT INTO `chat_groups` (`group_id`, `state`, `epoch`, `name`, `description`, `avatar`, `pinned_author`, `pinned_message`, `permissions`, `muted`, `muted_hlc`, `muted_device`, `favorite`, `favorite_hlc`, `favorite_device`)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
         ON CONFLICT (`group_id`) DO UPDATE SET `state` = `excluded`.`state`,
             `epoch` = `excluded`.`epoch`, `name` = `excluded`.`name`,
             `description` = `excluded`.`description`, `avatar` = `excluded`.`avatar`,
             `pinned_author` = `excluded`.`pinned_author`,
             `pinned_message` = `excluded`.`pinned_message`,
             `permissions` = `excluded`.`permissions`
         WHERE `excluded`.`epoch` >= `chat_groups`.`epoch`",
        params![
            group.group_id,
            state_code(group.state),
            into_i64(group.epoch)?,
            group.name,
            group.description,
            group.avatar,
            group.pinned_author,
            group.pinned_message.as_ref().map(<[u8; 16]>::as_slice),
            group.permissions,
            i64::from(group.muted.value),
            into_i64(group.muted.hlc)?,
            group.muted.device,
            i64::from(group.favorite.value),
            into_i64(group.favorite.hlc)?,
            group.favorite.device,
        ],
    )?;
    Ok(())
}

pub(super) fn save_group_member_tx(
    tx: &Transaction<'_>,
    member: &GroupMember,
) -> Result<(), Error> {
    validate_member(member)?;
    if !member_capacity_available(tx, member)? {
        return Err(Error::InvalidSetting);
    }
    tx.execute(
        "INSERT INTO `chat_group_members` (`group_id`, `peer_id`, `role`, `state`, `source`, `added_by`, `via_link`, `since_epoch`, `display_name`, `photo`, `card_hlc`, `card_device`, `card_operation`)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
         ON CONFLICT (`group_id`, `peer_id`) DO UPDATE SET `role` = `excluded`.`role`,
             `state` = `excluded`.`state`, `source` = `excluded`.`source`,
             `added_by` = `excluded`.`added_by`, `via_link` = `excluded`.`via_link`,
             `since_epoch` = `excluded`.`since_epoch`, `display_name` = `excluded`.`display_name`,
             `photo` = `excluded`.`photo`, `card_hlc` = `excluded`.`card_hlc`,
             `card_device` = `excluded`.`card_device`, `card_operation` = `excluded`.`card_operation`
         WHERE `excluded`.`since_epoch` > `chat_group_members`.`since_epoch`
             OR (`excluded`.`since_epoch` = `chat_group_members`.`since_epoch`
                 AND (`excluded`.`card_hlc`, `excluded`.`card_device`, `excluded`.`card_operation`)
                     > (`chat_group_members`.`card_hlc`, `chat_group_members`.`card_device`, `chat_group_members`.`card_operation`))",
        params![
            member.group_id,
            member.peer_id,
            role_code(member.role),
            state_code(member.state),
            source_code(member.source),
            member.added_by,
            member.via_link.as_ref().map(<[u8; 16]>::as_slice),
            into_i64(member.since_epoch)?,
            member.card.value.display_name,
            member.card.value.photo,
            into_i64(member.card.hlc)?,
            member.card.device,
            member.card.value.operation.as_ref().map(<[u8; 16]>::as_slice),
        ],
    )?;
    Ok(())
}

pub(super) fn append_group_event_tx(
    tx: &Transaction<'_>,
    event: &GroupEvent,
) -> Result<i64, Error> {
    validate_event(event)?;
    tx.execute(
        "INSERT INTO `chat_group_events` (`group_id`, `epoch`, `kind`, `actor`, `target`, `after_arrival`, `at_ms`, `detail`)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            event.group_id,
            into_i64(event.epoch)?,
            event.kind,
            event.actor,
            event.target,
            into_i64(event.after_arrival)?,
            event.at_ms,
            event.detail,
        ],
    )?;
    Ok(tx.last_insert_rowid())
}

fn member_capacity_available(tx: &Transaction<'_>, member: &GroupMember) -> Result<bool, Error> {
    if !matches!(
        member.state,
        GroupState::Invited | GroupState::Member | GroupState::AwaitingApproval
    ) {
        return Ok(true);
    }
    let (count, current): (i64, bool) = tx.query_row(
        "SELECT (SELECT COUNT(*) FROM `chat_group_members`
                  WHERE `group_id` = ?1 AND `state` IN (1, 2, 5)),
                EXISTS(SELECT 1 FROM `chat_group_members`
                  WHERE `group_id` = ?1 AND `peer_id` = ?2 AND `state` IN (1, 2, 5))",
        params![member.group_id, member.peer_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    Ok(count < i64::from(super::MAX_GROUP_MEMBERS) || current)
}

fn id16(value: Vec<u8>) -> Result<[u8; 16], Error> {
    value.try_into().map_err(|_| Error::InvalidSetting)
}

fn id32(value: Vec<u8>) -> Result<[u8; 32], Error> {
    value.try_into().map_err(|_| Error::InvalidSetting)
}

fn optional_id16(value: Option<Vec<u8>>) -> Result<Option<[u8; 16]>, Error> {
    value.map(id16).transpose()
}

fn local_bool(value: i64, hlc: i64, device: Vec<u8>) -> Result<LocalValue<bool>, Error> {
    Ok(LocalValue {
        value: from_bool(value)?,
        hlc: from_u64(hlc)?,
        device,
    })
}

fn group_row(row: &Row<'_>) -> Result<Group, Error> {
    Ok(Group {
        group_id: row.get(0)?,
        state: state_from_code(row.get(1)?)?,
        epoch: from_u64(row.get(2)?)?,
        name: row.get(3)?,
        description: row.get(4)?,
        avatar: row.get(5)?,
        pinned_author: row.get(6)?,
        pinned_message: optional_id16(row.get(7)?)?,
        permissions: row.get(8)?,
        muted: local_bool(row.get(9)?, row.get(10)?, row.get(11)?)?,
        favorite: local_bool(row.get(12)?, row.get(13)?, row.get(14)?)?,
    })
}

fn member_row(row: &Row<'_>) -> Result<GroupMember, Error> {
    Ok(GroupMember {
        group_id: row.get(0)?,
        peer_id: row.get(1)?,
        role: role_from_code(row.get(2)?)?,
        state: state_from_code(row.get(3)?)?,
        source: source_from_code(row.get(4)?)?,
        added_by: row.get(5)?,
        via_link: optional_id16(row.get(6)?)?,
        since_epoch: from_u64(row.get(7)?)?,
        card: LocalValue {
            value: MemberCard {
                display_name: row.get(8)?,
                photo: row.get(9)?,
                operation: optional_id16(row.get(12)?)?,
            },
            hlc: from_u64(row.get(10)?)?,
            device: row.get(11)?,
        },
    })
}

fn link_row(row: &Row<'_>) -> Result<GroupLink, Error> {
    Ok(GroupLink {
        group_id: row.get(0)?,
        link_id: id16(row.get(1)?)?,
        sealed_secret: row.get(2)?,
        created_by: row.get(3)?,
        created_epoch: from_u64(row.get(4)?)?,
        revoked_epoch: row.get::<_, Option<i64>>(5)?.map(from_u64).transpose()?,
        expires_at_ms: row.get(6)?,
        max_uses: row.get(7)?,
        approval: from_bool(row.get(8)?)?,
    })
}

fn cursor_row(row: &Row<'_>) -> Result<GroupCursor, Error> {
    Ok(GroupCursor {
        group_id: row.get(0)?,
        topic: id32(row.get(1)?)?,
        node: row.get(2)?,
        epoch: from_u64(row.get(3)?)?,
        seq: from_u64(row.get(4)?)?,
    })
}

fn mention_row(row: &Row<'_>) -> Result<GroupMention, Error> {
    Ok(GroupMention {
        group_id: row.get(0)?,
        author: row.get(1)?,
        message_id: id16(row.get(2)?)?,
        unread: from_bool(row.get(3)?)?,
    })
}

/// Stored group ID and canonical bytes of one pending join request.
pub(super) type PendingGroupJoinRequest = (Vec<u8>, Vec<u8>);

fn pending_row(row: &Row<'_>) -> Result<PendingGroupJoinRequest, Error> {
    let group_id = id32(row.get(0)?)?;
    let request: Vec<u8> = row.get(1)?;
    if request.len() > 1024 {
        return Err(Error::InvalidSetting);
    }
    Ok((group_id.to_vec(), request))
}

fn event_row(row: &Row<'_>) -> Result<GroupEvent, Error> {
    Ok(GroupEvent {
        event_order: row.get(0)?,
        group_id: row.get(1)?,
        epoch: from_u64(row.get(2)?)?,
        kind: row.get(3)?,
        actor: row.get(4)?,
        target: row.get(5)?,
        after_arrival: from_u64(row.get(6)?)?,
        at_ms: row.get(7)?,
        detail: row.get(8)?,
    })
}

impl Store {
    /// Insert or epoch-update group properties. Local flags are changed only by `set_group_flag`.
    ///
    /// # Errors
    /// Returns validation, clock-range or SQLite errors.
    pub fn save_group(&self, group: &Group) -> Result<(), Error> {
        save_group_on(&self.db, group)
    }

    /// Read one group with its local flags.
    ///
    /// # Errors
    /// Returns corrupt-state, clock-range or SQLite errors.
    pub fn group(&self, group_id: &[u8]) -> Result<Option<Group>, Error> {
        match self
            .db
            .query_row(
                "SELECT `group_id`, `state`, `epoch`, `name`, `description`, `avatar`, `pinned_author`, `pinned_message`, `permissions`, `muted`, `muted_hlc`, `muted_device`, `favorite`, `favorite_hlc`, `favorite_device` FROM `chat_groups` WHERE `group_id` = ?1",
                [group_id],
                |row| Ok(group_row(row)),
            )
            .optional()?
        {
            Some(group) => Ok(Some(group?)),
            None => Ok(None),
        }
    }

    /// Read groups in name/ID order within the shared result budget.
    ///
    /// # Errors
    /// Returns corrupt-state, clock-range, result-budget or SQLite errors.
    pub fn groups(&self) -> Result<Vec<Group>, Error> {
        let mut statement = self.db.prepare(
            "SELECT `group_id`, `state`, `epoch`, `name`, `description`, `avatar`, `pinned_author`, `pinned_message`, `permissions`, `muted`, `muted_hlc`, `muted_device`, `favorite`, `favorite_hlc`, `favorite_device` FROM `chat_groups` ORDER BY `name`, `group_id`",
        )?;
        let rows = statement.query_map([], |row| Ok(group_row(row)))?;
        collect_bounded(rows.map(|result| result?), MAX_RESULT_ROWS)
    }

    /// Apply one local flag by HLC and device. An older or equal-authority write is ignored.
    ///
    /// # Errors
    /// Returns validation, clock-range or SQLite errors.
    pub fn set_group_flag(
        &self,
        group_id: &[u8],
        flag: GroupFlag,
        value: bool,
        hlc: u64,
        device: &[u8],
    ) -> Result<bool, Error> {
        if group_id.is_empty() {
            return Err(Error::InvalidSetting);
        }
        let at = into_i64(hlc)?;
        let changed = match flag {
            GroupFlag::Muted => self.db.execute(
                "INSERT INTO `chat_groups` (`group_id`, `state`, `epoch`, `muted`, `muted_hlc`, `muted_device`)
                 VALUES (?1, 2, 0, ?2, ?3, ?4)
                 ON CONFLICT (`group_id`) DO UPDATE SET `muted` = `excluded`.`muted`,
                     `muted_hlc` = `excluded`.`muted_hlc`, `muted_device` = `excluded`.`muted_device`
                 WHERE (`excluded`.`muted_hlc`, `excluded`.`muted_device`, `excluded`.`muted`)
                     > (`chat_groups`.`muted_hlc`, `chat_groups`.`muted_device`, `chat_groups`.`muted`)",
                params![group_id, i64::from(value), at, device],
            )?,
            GroupFlag::Favorite => self.db.execute(
                "INSERT INTO `chat_groups` (`group_id`, `state`, `epoch`, `favorite`, `favorite_hlc`, `favorite_device`)
                 VALUES (?1, 2, 0, ?2, ?3, ?4)
                 ON CONFLICT (`group_id`) DO UPDATE SET `favorite` = `excluded`.`favorite`,
                     `favorite_hlc` = `excluded`.`favorite_hlc`, `favorite_device` = `excluded`.`favorite_device`
                 WHERE (`excluded`.`favorite_hlc`, `excluded`.`favorite_device`, `excluded`.`favorite`)
                     > (`chat_groups`.`favorite_hlc`, `chat_groups`.`favorite_device`, `chat_groups`.`favorite`)",
                params![group_id, i64::from(value), at, device],
            )?,
        };
        Ok(changed != 0)
    }

    /// Insert or epoch-update a member and its card.
    ///
    /// # Errors
    /// Returns validation, clock-range or SQLite errors.
    pub fn save_group_member(&self, member: &GroupMember) -> Result<(), Error> {
        let tx = self.db.unchecked_transaction()?;
        save_group_member_tx(&tx, member)?;
        tx.commit()?;
        Ok(())
    }

    /// Read one member.
    ///
    /// # Errors
    /// Returns corrupt-state, clock-range or SQLite errors.
    pub fn group_member(
        &self,
        group_id: &[u8],
        peer_id: &str,
    ) -> Result<Option<GroupMember>, Error> {
        match self
            .db
            .query_row(
                "SELECT `group_id`, `peer_id`, `role`, `state`, `source`, `added_by`, `via_link`, `since_epoch`, `display_name`, `photo`, `card_hlc`, `card_device`, `card_operation` FROM `chat_group_members` WHERE `group_id` = ?1 AND `peer_id` = ?2",
                params![group_id, peer_id],
                |row| Ok(member_row(row)),
            )
            .optional()?
        {
            Some(member) => Ok(Some(member?)),
            None => Ok(None),
        }
    }

    /// Read members in peer order.
    ///
    /// # Errors
    /// Returns corrupt-state, clock-range, result-budget or SQLite errors.
    pub fn group_members(&self, group_id: &[u8]) -> Result<Vec<GroupMember>, Error> {
        let mut statement = self.db.prepare(
            "SELECT `group_id`, `peer_id`, `role`, `state`, `source`, `added_by`, `via_link`, `since_epoch`, `display_name`, `photo`, `card_hlc`, `card_device`, `card_operation` FROM `chat_group_members` WHERE `group_id` = ?1 ORDER BY `peer_id`",
        )?;
        let rows = statement.query_map([group_id], |row| Ok(member_row(row)))?;
        collect_bounded(rows.map(|result| result?), MAX_RESULT_ROWS)
    }

    /// Insert or epoch-update an invite link.
    ///
    /// # Errors
    /// Returns validation, clock-range or SQLite errors.
    pub fn save_group_link(&self, link: &GroupLink) -> Result<(), Error> {
        validate_link(link)?;
        self.db.execute(
            "INSERT INTO `chat_group_links` (`group_id`, `link_id`, `sealed_secret`, `created_by`, `created_epoch`, `revoked_epoch`, `expires_at_ms`, `max_uses`, `approval`)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT (`group_id`, `link_id`) DO UPDATE SET `sealed_secret` = `excluded`.`sealed_secret`,
                 `created_by` = `excluded`.`created_by`, `created_epoch` = `excluded`.`created_epoch`,
                 `revoked_epoch` = `excluded`.`revoked_epoch`, `expires_at_ms` = `excluded`.`expires_at_ms`,
                 `max_uses` = `excluded`.`max_uses`, `approval` = `excluded`.`approval`
             WHERE `excluded`.`created_epoch` >= `chat_group_links`.`created_epoch`",
            params![
                link.group_id,
                link.link_id.as_slice(),
                link.sealed_secret,
                link.created_by,
                into_i64(link.created_epoch)?,
                link.revoked_epoch.map(into_i64).transpose()?,
                link.expires_at_ms,
                link.max_uses,
                i64::from(link.approval),
            ],
        )?;
        Ok(())
    }

    /// Revoke a link only if this epoch is newer than its current revocation.
    ///
    /// # Errors
    /// Returns validation, clock-range or SQLite errors.
    pub fn revoke_group_link(
        &self,
        group_id: &[u8],
        link_id: &[u8; 16],
        epoch: u64,
    ) -> Result<bool, Error> {
        let changed = self.db.execute(
            "UPDATE `chat_group_links` SET `revoked_epoch` = ?3
             WHERE `group_id` = ?1 AND `link_id` = ?2
                 AND (`revoked_epoch` IS NULL OR `revoked_epoch` < ?3)",
            params![group_id, link_id.as_slice(), into_i64(epoch)?],
        )?;
        Ok(changed != 0)
    }

    /// Read links in ID order.
    ///
    /// # Errors
    /// Returns corrupt-state, clock-range, result-budget or SQLite errors.
    pub fn group_links(&self, group_id: &[u8]) -> Result<Vec<GroupLink>, Error> {
        let mut statement = self.db.prepare(
            "SELECT `group_id`, `link_id`, `sealed_secret`, `created_by`, `created_epoch`, `revoked_epoch`, `expires_at_ms`, `max_uses`, `approval` FROM `chat_group_links` WHERE `group_id` = ?1 ORDER BY `link_id`",
        )?;
        let rows = statement.query_map([group_id], |row| Ok(link_row(row)))?;
        collect_bounded(rows.map(|result| result?), MAX_RESULT_ROWS)
    }

    /// Persist one pending join request, ignoring an exact replay.
    ///
    /// # Errors
    /// Returns validation or SQLite errors.
    pub fn save_pending_group_join_request(
        &self,
        group_id: &[u8],
        requester: &str,
        request_id: &[u8; 16],
        request: &[u8],
    ) -> Result<(), Error> {
        if group_id.len() != 16 || requester.len() != 64 || request.len() > 1024 {
            return Err(Error::InvalidSetting);
        }
        self.db.execute(
            "INSERT OR IGNORE INTO `chat_group_pending_join_requests` (`group_id`, `requester`, `request_id`, `request`) VALUES (?1, ?2, ?3, ?4)",
            params![group_id, requester, request_id.as_slice(), request],
        )?;
        Ok(())
    }

    /// Read pending requests in deterministic group/requester/ID order.
    ///
    /// # Errors
    /// Returns corrupt-state, result-budget or SQLite errors.
    pub fn pending_group_join_requests(&self) -> Result<Vec<PendingGroupJoinRequest>, Error> {
        let mut statement = self.db.prepare(
            "SELECT `group_id`, `request` FROM `chat_group_pending_join_requests` ORDER BY `group_id`, `requester`, `request_id`",
        )?;
        let rows = statement.query_map([], |row| Ok(pending_row(row)))?;
        collect_bounded(rows.map(|result| result?), MAX_RESULT_ROWS)
    }

    /// Save a monotonically advancing per-node cursor.
    ///
    /// # Errors
    /// Returns validation, clock-range or SQLite errors.
    pub fn save_group_cursor(&self, cursor: &GroupCursor) -> Result<(), Error> {
        validate_cursor(cursor)?;
        self.db.execute(
            "INSERT INTO `chat_group_cursors` (`group_id`, `topic`, `node`, `epoch`, `seq`)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (`group_id`, `topic`, `node`) DO UPDATE SET `epoch` = `excluded`.`epoch`, `seq` = `excluded`.`seq`
             WHERE (`excluded`.`epoch`, `excluded`.`seq`) >= (`chat_group_cursors`.`epoch`, `chat_group_cursors`.`seq`)",
            params![
                cursor.group_id,
                cursor.topic.as_slice(),
                cursor.node,
                into_i64(cursor.epoch)?,
                into_i64(cursor.seq)?,
            ],
        )?;
        Ok(())
    }

    /// Read cursors in node order.
    ///
    /// # Errors
    /// Returns corrupt-state, clock-range, result-budget or SQLite errors.
    pub fn group_cursors(&self, group_id: &[u8]) -> Result<Vec<GroupCursor>, Error> {
        let mut statement = self.db.prepare(
            "SELECT `group_id`, `topic`, `node`, `epoch`, `seq` FROM `chat_group_cursors` WHERE `group_id` = ?1 ORDER BY `node`",
        )?;
        let rows = statement.query_map([group_id], |row| Ok(cursor_row(row)))?;
        collect_bounded(rows.map(|result| result?), MAX_RESULT_ROWS)
    }

    /// Insert or update a mention's unread state.
    ///
    /// # Errors
    /// Returns validation or SQLite errors.
    pub fn save_group_mention(&self, mention: &GroupMention) -> Result<(), Error> {
        validate_mention(mention)?;
        self.db.execute(
            "INSERT INTO `chat_group_mentions` (`group_id`, `author`, `message_id`, `unread`)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (`group_id`, `author`, `message_id`) DO UPDATE SET `unread` = `excluded`.`unread`",
            params![
                mention.group_id,
                mention.author,
                mention.message_id.as_slice(),
                i64::from(mention.unread),
            ],
        )?;
        Ok(())
    }

    /// Read mentions in author/message order.
    ///
    /// # Errors
    /// Returns corrupt-state, result-budget or SQLite errors.
    pub fn group_mentions(&self, group_id: &[u8]) -> Result<Vec<GroupMention>, Error> {
        let mut statement = self.db.prepare(
            "SELECT `group_id`, `author`, `message_id`, `unread` FROM `chat_group_mentions` WHERE `group_id` = ?1 ORDER BY `author`, `message_id`",
        )?;
        let rows = statement.query_map([group_id], |row| Ok(mention_row(row)))?;
        collect_bounded(rows.map(|result| result?), MAX_RESULT_ROWS)
    }

    /// Delete only the system events and mentions of one group, preserving membership and history.
    ///
    /// # Errors
    /// Returns conversion or SQLite errors.
    pub fn clear_group_feed(&self, group_id: &[u8]) -> Result<u64, Error> {
        let tx = self.db.unchecked_transaction()?;
        let events = tx.execute(
            "DELETE FROM `chat_group_events` WHERE `group_id` = ?1",
            [group_id],
        )?;
        let mentions = tx.execute(
            "DELETE FROM `chat_group_mentions` WHERE `group_id` = ?1",
            [group_id],
        )?;
        tx.commit()?;
        Ok(u64::try_from(events)
            .map_err(|_| Error::ClockRange)?
            .saturating_add(u64::try_from(mentions).map_err(|_| Error::ClockRange)?))
    }

    /// Append one system event and return its stable order.
    ///
    /// # Errors
    /// Returns validation, clock-range or SQLite errors.
    pub fn append_group_event(&self, event: &GroupEvent) -> Result<i64, Error> {
        let tx = self.db.unchecked_transaction()?;
        let order = append_group_event_tx(&tx, event)?;
        tx.commit()?;
        Ok(order)
    }

    /// Read system events in feed order.
    ///
    /// # Errors
    /// Returns corrupt-state, clock-range, result-budget or SQLite errors.
    pub fn group_events(&self, group_id: &[u8]) -> Result<Vec<GroupEvent>, Error> {
        let mut statement = self.db.prepare(
            "SELECT `event_order`, `group_id`, `epoch`, `kind`, `actor`, `target`, `after_arrival`, `at_ms`, `detail` FROM `chat_group_events` WHERE `group_id` = ?1 ORDER BY `after_arrival`, `event_order`",
        )?;
        let rows = statement.query_map([group_id], |row| Ok(event_row(row)))?;
        collect_bounded(rows.map(|result| result?), MAX_RESULT_ROWS)
    }
}
