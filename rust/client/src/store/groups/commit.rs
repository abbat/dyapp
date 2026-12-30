use super::super::{Error, Store};
use super::api::{append_group_event_tx, save_group_member_tx, save_group_on};
use super::model::{into_i64, validate_event, GroupRole, GroupSource, GroupState};
use crate::PreparedEnvelope;
use dyapp_messaging::mls::{GroupMemberMetadata, GroupMetadata};
use rusqlite::params;

/// System event recording a group's creation.
pub const GROUP_EVENT_CREATED: u8 = 1;
/// System event recording a member added by an owner or admin.
pub const GROUP_EVENT_MEMBER_ADDED: u8 = 2;
/// System event recording a member removed by an owner or admin.
pub const GROUP_EVENT_MEMBER_REMOVED: u8 = 3;
/// System event recording a member banned by the owner.
pub const GROUP_EVENT_MEMBER_BANNED: u8 = 4;

fn local_member(
    group_id: &[u8],
    member: &GroupMemberMetadata,
    current: Option<super::GroupMember>,
) -> Result<super::GroupMember, Error> {
    let role = GroupRole::try_from(member.role).map_err(|_| Error::InvalidSetting)?;
    let state = GroupState::try_from(member.state).map_err(|_| Error::InvalidSetting)?;
    let source = GroupSource::try_from(member.source).map_err(|_| Error::InvalidSetting)?;
    let via_link = member
        .via_link
        .as_ref()
        .map(|id| <[u8; 16]>::try_from(id.as_slice()).map_err(|_| Error::InvalidSetting))
        .transpose()?;
    let card = current.map_or_else(
        || super::LocalValue {
            value: super::MemberCard {
                display_name: None,
                photo: None,
                operation: None,
            },
            hlc: 0,
            device: Vec::new(),
        },
        |member| member.card,
    );
    Ok(super::GroupMember {
        group_id: group_id.to_vec(),
        peer_id: member.peer_id.clone(),
        role,
        state,
        source,
        added_by: member.added_by.clone(),
        via_link,
        since_epoch: member.since_epoch,
        card,
    })
}

fn local_group(
    metadata: &GroupMetadata,
    current: Option<super::Group>,
) -> Result<super::Group, Error> {
    let (state, muted, favorite) = current.map_or_else(
        || {
            (
                GroupState::Member,
                super::LocalValue {
                    value: false,
                    hlc: 0,
                    device: Vec::new(),
                },
                super::LocalValue {
                    value: false,
                    hlc: 0,
                    device: Vec::new(),
                },
            )
        },
        |group| (group.state, group.muted, group.favorite),
    );
    Ok(super::Group {
        group_id: metadata.group_id.clone(),
        state,
        epoch: metadata.epoch,
        name: metadata.name.clone(),
        description: metadata.description.clone(),
        avatar: metadata.avatar.clone(),
        pinned_author: metadata.pinned_author.clone(),
        pinned_message: metadata
            .pinned_message
            .as_ref()
            .map(|id| <[u8; 16]>::try_from(id.as_slice()).map_err(|_| Error::InvalidSetting))
            .transpose()?,
        permissions: metadata.permissions,
        muted,
        favorite,
    })
}

fn stage_event(tx: &rusqlite::Transaction<'_>, event: &super::GroupEvent) -> Result<i64, Error> {
    validate_event(event)?;
    let existing = tx.query_row(
        "SELECT `event_order` FROM `chat_group_events`
         WHERE `group_id` = ?1 AND `epoch` = ?2 AND `kind` = ?3 AND `actor` = ?4 AND `target` IS ?5",
        params![event.group_id, into_i64(event.epoch)?, event.kind, event.actor, event.target],
        |row| row.get::<_, i64>(0),
    );
    match existing {
        Ok(order) => Ok(order),
        Err(rusqlite::Error::QueryReturnedNoRows) => append_group_event_tx(tx, event),
        Err(error) => Err(error.into()),
    }
}

fn stage_join_request(
    tx: &rusqlite::Transaction<'_>,
    metadata: &GroupMetadata,
    join_request: Option<(&str, [u8; 16])>,
) -> Result<(), Error> {
    if let Some((requester, request_id)) = join_request {
        tx.execute(
            "INSERT INTO `chat_group_join_requests` (`group_id`, `requester`, `request_id`) VALUES (?1, ?2, ?3)",
            params![metadata.group_id, requester, request_id.as_slice()],
        )?;
        tx.execute(
            "DELETE FROM `chat_group_pending_join_requests` WHERE `group_id` = ?1 AND `requester` = ?2 AND `request_id` = ?3",
            params![metadata.group_id, requester, request_id.as_slice()],
        )?;
    }
    Ok(())
}

impl Store {
    /// Persist one MLS metadata projection, its optional system event and mailbox writes atomically.
    ///
    /// # Errors
    /// Returns conversion, validation, stale-state, duplicate-event or SQLite errors.
    pub fn stage_group_metadata(
        &self,
        metadata: &GroupMetadata,
        event: Option<&super::GroupEvent>,
        sealed_device: &[u8],
        writes: &[PreparedEnvelope],
        join_request: Option<(&str, [u8; 16])>,
    ) -> Result<i64, Error> {
        let current_group = self.group(&metadata.group_id)?;
        if current_group
            .as_ref()
            .is_some_and(|group| group.epoch > metadata.epoch)
        {
            return Err(Error::InvalidSetting);
        }
        let current_members = self.group_members(&metadata.group_id)?;
        let group = local_group(metadata, current_group)?;
        let members = metadata
            .members
            .iter()
            .map(|member| {
                let current = current_members
                    .iter()
                    .find(|current| current.peer_id == member.peer_id)
                    .cloned();
                local_member(&metadata.group_id, member, current)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let tx = self.db.unchecked_transaction()?;
        save_group_on(&tx, &group)?;
        for member in &members {
            save_group_member_tx(&tx, member)?;
        }
        stage_join_request(&tx, metadata, join_request)?;
        let order = event.map_or(Ok(0), |event| stage_event(&tx, event))?;
        Store::stage_outbound_tx(&tx, None, sealed_device, writes, true)?;
        tx.commit()?;
        Ok(order)
    }
}
