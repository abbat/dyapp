#[path = "invites.rs"]
pub(crate) mod invites;

use super::{prepare, Error, Session};
use crate::chat;
use crate::store::groups::{
    GroupMemberMetadata, GroupMetadata, GroupRole, GroupSource, GroupState, GROUP_PERMISSIONS_MASK,
};
use dyapp_messaging::mls::Received;
use dyapp_p2p_net::proto::EnvelopeClass;
use dyapp_profile::VerifiedProfile;

fn member(
    peer_id: String,
    role: GroupRole,
    epoch: u64,
    added_by: Option<String>,
) -> GroupMemberMetadata {
    GroupMemberMetadata {
        peer_id,
        role: i32::from(role),
        state: i32::from(GroupState::Member),
        source: i32::from(GroupSource::AddedByMember),
        added_by,
        via_link: None,
        since_epoch: epoch,
    }
}

fn creation_event(group: &GroupMetadata) -> Result<crate::store::groups::GroupEvent, Error> {
    let actor = group
        .members
        .iter()
        .find(|member| member.role == i32::from(GroupRole::Owner))
        .map(|member| member.peer_id.clone())
        .ok_or(Error::Mls(dyapp_messaging::mls::Error::Unexpected))?;
    membership_event(
        group,
        crate::store::groups::GROUP_EVENT_CREATED,
        actor,
        None,
    )
}

fn membership_event(
    group: &GroupMetadata,
    kind: u8,
    actor: String,
    target: Option<String>,
) -> Result<crate::store::groups::GroupEvent, Error> {
    Ok(crate::store::groups::GroupEvent {
        event_order: 0,
        group_id: group.group_id.clone(),
        epoch: group.epoch,
        kind,
        actor,
        target,
        after_arrival: 0,
        at_ms: i64::try_from(crate::now_ms()).map_err(crate::clock_range)?,
        detail: None,
    })
}

fn added_event(
    metadata: &GroupMetadata,
    actor: String,
    target: String,
) -> Result<crate::store::groups::GroupEvent, Error> {
    membership_event(
        metadata,
        crate::store::groups::GROUP_EVENT_MEMBER_ADDED,
        actor,
        Some(target),
    )
}

fn banned_event(
    metadata: &GroupMetadata,
    actor: String,
    target: &str,
) -> Result<crate::store::groups::GroupEvent, Error> {
    membership_event(
        metadata,
        crate::store::groups::GROUP_EVENT_MEMBER_BANNED,
        actor,
        Some(target.to_owned()),
    )
}

fn metadata_for_group(
    group: &dyapp_messaging::mls::Group,
    owner: &str,
    name: &str,
    description: &str,
    packages: &[(Vec<u8>, Vec<u8>)],
) -> Result<GroupMetadata, dyapp_messaging::mls::Error> {
    let mut members = vec![member(owner.to_owned(), GroupRole::Owner, 1, None)];
    members.extend(
        packages
            .iter()
            .map(|_| member(String::new(), GroupRole::Member, 1, Some(owner.to_owned()))),
    );
    let peer_ids = group.members()?;
    if peer_ids.len() != members.len() {
        return Err(dyapp_messaging::mls::Error::Unexpected);
    }
    for (member, peer_id) in members.iter_mut().zip(peer_ids) {
        member.peer_id = peer_id;
    }
    Ok(GroupMetadata {
        group_id: group.id().to_vec(),
        epoch: group
            .epoch()
            .checked_add(1)
            .ok_or(dyapp_messaging::mls::Error::Metadata("epoch overflow"))?,
        name: name.to_owned(),
        description: description.to_owned(),
        permissions: GROUP_PERMISSIONS_MASK,
        members,
        avatar: None,
        pinned_author: None,
        pinned_message: None,
    })
}

pub(super) fn authorize_membership(metadata: &GroupMetadata, actor: &str) -> Result<(), Error> {
    let permitted = metadata.members.iter().any(|member| {
        member.peer_id == actor
            && member.state == i32::from(GroupState::Member)
            && matches!(
                member.role,
                value if value == i32::from(GroupRole::Owner)
                    || value == i32::from(GroupRole::Admin)
            )
    });
    if permitted {
        Ok(())
    } else {
        Err(Error::UnauthorizedGroup)
    }
}

fn authorize_owner(metadata: &GroupMetadata, actor: &str) -> Result<(), Error> {
    if metadata.members.iter().any(|member| {
        member.peer_id == actor
            && member.state == i32::from(GroupState::Member)
            && member.role == i32::from(GroupRole::Owner)
    }) {
        Ok(())
    } else {
        Err(Error::UnauthorizedGroup)
    }
}

fn added_peer(group: &dyapp_messaging::mls::Group, before: &[String]) -> Result<String, Error> {
    let added = group
        .members()?
        .into_iter()
        .filter(|peer_id| !before.contains(peer_id))
        .collect::<std::collections::HashSet<_>>();
    if added.len() != 1 {
        return Err(Error::Mls(dyapp_messaging::mls::Error::Unexpected));
    }
    added
        .into_iter()
        .next()
        .ok_or(Error::Mls(dyapp_messaging::mls::Error::Unexpected))
}

fn metadata_with_added(
    mut metadata: GroupMetadata,
    target: &str,
    actor: &str,
    via_link: Option<[u8; 16]>,
) -> Result<GroupMetadata, Error> {
    metadata.epoch =
        metadata
            .epoch
            .checked_add(2)
            .ok_or(Error::Mls(dyapp_messaging::mls::Error::Metadata(
                "epoch overflow",
            )))?;
    let mut added = member(
        target.to_owned(),
        GroupRole::Member,
        metadata.epoch,
        Some(actor.to_owned()),
    );
    if let Some(link_id) = via_link {
        added.source = i32::from(GroupSource::JoinedThroughLink);
        added.via_link = Some(link_id.to_vec());
    }
    metadata.members.push(added);
    Ok(metadata)
}

fn metadata_with_state(
    mut metadata: GroupMetadata,
    target: &str,
    state: GroupState,
) -> Result<GroupMetadata, Error> {
    metadata.epoch =
        metadata
            .epoch
            .checked_add(2)
            .ok_or(Error::Mls(dyapp_messaging::mls::Error::Metadata(
                "epoch overflow",
            )))?;
    let member = metadata
        .members
        .iter_mut()
        .find(|member| member.peer_id == target)
        .ok_or(Error::Mls(dyapp_messaging::mls::Error::Unexpected))?;
    member.state = i32::from(state);
    member.since_epoch = metadata.epoch;
    Ok(metadata)
}

fn metadata_with_role(
    mut metadata: GroupMetadata,
    target: &str,
    role: GroupRole,
) -> Result<GroupMetadata, Error> {
    metadata.epoch =
        metadata
            .epoch
            .checked_add(1)
            .ok_or(Error::Mls(dyapp_messaging::mls::Error::Metadata(
                "epoch overflow",
            )))?;
    let member = metadata
        .members
        .iter_mut()
        .find(|member| member.peer_id == target && member.state == i32::from(GroupState::Member))
        .ok_or(Error::Mls(dyapp_messaging::mls::Error::Unexpected))?;
    if member.role == i32::from(GroupRole::Owner) || role == GroupRole::Owner {
        return Err(Error::UnauthorizedGroup);
    }
    if member.role == i32::from(role) {
        return Err(Error::Mls(dyapp_messaging::mls::Error::Unexpected));
    }
    member.role = i32::from(role);
    Ok(metadata)
}

fn removal_commit(
    group: &mut dyapp_messaging::mls::Group,
    device: &dyapp_messaging::mls::Device,
    target: &str,
    current: GroupMetadata,
    state: GroupState,
    profiles: &[VerifiedProfile],
) -> Result<(GroupMetadata, Vec<chat::Delivery>), Error> {
    let membership_commit = group.remove_member(device, target, profiles)?;
    let metadata = metadata_with_state(current, target, state)?;
    let metadata_commit = group.set_metadata(device, &metadata)?;
    let mut deliveries = chat::to_members(group, &membership_commit)?;
    deliveries.extend(chat::to_members(group, &metadata_commit)?);
    Ok((metadata, deliveries))
}

fn addition_deliveries(
    group: &dyapp_messaging::mls::Group,
    packages: &[(Vec<u8>, Vec<u8>)],
    membership_commit: &[u8],
    welcome: &[u8],
    metadata_commit: &[u8],
) -> Result<Vec<chat::Delivery>, Error> {
    let mut deliveries = chat::to_members(group, membership_commit)?;
    deliveries.retain(|delivery| {
        !packages
            .iter()
            .any(|(mailbox, _)| *mailbox == delivery.mailbox)
    });
    deliveries.extend(packages.iter().map(|(mailbox, _)| chat::Delivery {
        mailbox: mailbox.clone(),
        mls: welcome.to_vec(),
    }));
    deliveries.extend(chat::to_members(group, metadata_commit)?);
    Ok(deliveries)
}

fn refuse_banned_packages(
    device: &dyapp_messaging::mls::Device,
    metadata: &GroupMetadata,
    packages: &[(Vec<u8>, Vec<u8>)],
    profiles: &[VerifiedProfile],
) -> Result<(), Error> {
    for (_, package) in packages {
        let target = device.key_package_owner(package, profiles)?;
        if metadata
            .members
            .iter()
            .any(|member| member.peer_id == target && member.state == i32::from(GroupState::Banned))
        {
            return Err(Error::UnauthorizedGroup);
        }
    }
    Ok(())
}

fn metadata_event(
    store: &crate::store::Store,
    metadata: &GroupMetadata,
    actor: String,
) -> Result<Option<crate::store::groups::GroupEvent>, Error> {
    let current = store.group_members(&metadata.group_id)?;
    let added = metadata.members.iter().find(|member| {
        member.state == i32::from(GroupState::Member)
            && !current.iter().any(|known| known.peer_id == member.peer_id)
    });
    let removed = metadata.members.iter().find(|member| {
        member.state == i32::from(GroupState::Removed)
            && current
                .iter()
                .any(|known| known.peer_id == member.peer_id && known.state == GroupState::Member)
    });
    let banned = metadata.members.iter().find(|member| {
        member.state == i32::from(GroupState::Banned)
            && current
                .iter()
                .any(|known| known.peer_id == member.peer_id && known.state == GroupState::Member)
    });
    if [added.is_some(), removed.is_some(), banned.is_some()]
        .into_iter()
        .filter(|changed| *changed)
        .count()
        > 1
    {
        return Err(Error::Mls(dyapp_messaging::mls::Error::Unexpected));
    }
    let (kind, member) = match (added, removed, banned) {
        (Some(member), None, None) => (crate::store::groups::GROUP_EVENT_MEMBER_ADDED, member),
        (None, Some(member), None) => (crate::store::groups::GROUP_EVENT_MEMBER_REMOVED, member),
        (None, None, Some(member)) => (crate::store::groups::GROUP_EVENT_MEMBER_BANNED, member),
        _ => return Ok(None),
    };
    membership_event(metadata, kind, actor, Some(member.peer_id.clone())).map(Some)
}

fn stage_current_metadata(
    group: &dyapp_messaging::mls::Group,
    device: &dyapp_messaging::mls::Device,
    store: &mut crate::store::Store,
    actor: String,
    seal_key: &[u8; 32],
) -> Result<(), Error> {
    let Some(metadata) = group.metadata_if_current()? else {
        store.stage_outbound(&device.seal(seal_key)?, &[])?;
        return Ok(());
    };
    let event = metadata_event(store, &metadata, actor)?;
    store.stage_group_metadata(
        &metadata,
        event.as_ref(),
        &device.seal(seal_key)?,
        &[],
        None,
    )?;
    Ok(())
}

fn apply_commit(
    group: &mut dyapp_messaging::mls::Group,
    device: &dyapp_messaging::mls::Device,
    store: &mut crate::store::Store,
    commit: &[u8],
    profiles: &[VerifiedProfile],
    seal_key: &[u8; 32],
) -> Result<(), Error> {
    let Received::Commit { sender } = group.process(device, commit, profiles)? else {
        return Err(Error::Mls(dyapp_messaging::mls::Error::Unexpected));
    };
    stage_current_metadata(group, device, store, sender, seal_key)
}

impl Session {
    /// Deliver one staged group operation through the exact durable outbox path.
    ///
    /// # Errors
    /// Returns delivery or storage errors after the operation was staged; callers must keep the
    /// staged group ID and retry through the outbox instead of drafting another Commit.
    pub async fn submit_group_writes(
        &mut self,
        nodes: &mut [crate::Node],
        writes: Vec<crate::PreparedEnvelope>,
        seal_key: &[u8; 32],
    ) -> Result<(), Error> {
        self.send_staged(nodes, writes, seal_key).await
    }

    /// Create a group and its first metadata Commit, returning personal Welcome/Commit writes.
    ///
    /// # Errors
    /// Returns invalidated-device, profile/MLS validation, storage or staging errors.
    pub fn create_group(
        &mut self,
        name: &str,
        description: &str,
        packages: &[(Vec<u8>, Vec<u8>)],
        profiles: &[VerifiedProfile],
        seal_key: &[u8; 32],
    ) -> Result<(Vec<u8>, Vec<crate::PreparedEnvelope>), Error> {
        let owner = self.store.owner_peer_id().to_owned();
        let device = self.device.as_ref().ok_or(Error::Invalidated)?;
        let staged = (|| {
            let (group, welcome, metadata_commit) = device.create_group_with_metadata(
                &packages
                    .iter()
                    .map(|(_, package)| package.clone())
                    .collect::<Vec<_>>(),
                profiles,
                |group| metadata_for_group(group, &owner, name, description, packages),
            )?;
            let metadata = group.metadata()?;
            let mut deliveries = packages
                .iter()
                .map(|(mailbox, _)| chat::Delivery {
                    mailbox: mailbox.clone(),
                    mls: welcome.clone(),
                })
                .collect::<Vec<_>>();
            deliveries.extend(chat::to_members(&group, &metadata_commit)?);
            let writes = prepare(&self.store, deliveries, EnvelopeClass::Message, seal_key)?;
            let event = creation_event(&metadata)?;
            self.store.stage_group_metadata(
                &metadata,
                Some(&event),
                &device.seal(seal_key)?,
                &writes,
                None,
            )?;
            Ok((group, writes))
        })();
        match staged {
            Ok((group, writes)) => {
                let id = group.id().to_vec();
                self.groups.push(group);
                Ok((id, writes))
            }
            Err(error) => {
                self.device = None;
                self.groups.clear();
                Err(error)
            }
        }
    }

    /// Add one identity's devices, then commit its member metadata and return personal writes.
    ///
    /// # Errors
    /// Returns unauthorized, invalidated-device, profile/MLS validation, storage or staging errors.
    pub fn add_group_member(
        &mut self,
        group_id: &[u8],
        packages: &[(Vec<u8>, Vec<u8>)],
        profiles: &[VerifiedProfile],
        seal_key: &[u8; 32],
    ) -> Result<Vec<crate::PreparedEnvelope>, Error> {
        self.add_group_member_with_source(group_id, packages, profiles, seal_key, None, None)
    }

    pub(crate) fn add_group_member_with_source(
        &mut self,
        group_id: &[u8],
        packages: &[(Vec<u8>, Vec<u8>)],
        profiles: &[VerifiedProfile],
        seal_key: &[u8; 32],
        via_link: Option<[u8; 16]>,
        join_request: Option<(&str, [u8; 16])>,
    ) -> Result<Vec<crate::PreparedEnvelope>, Error> {
        let actor = self.store.owner_peer_id().to_owned();
        let device = self.device.as_ref().ok_or(Error::Invalidated)?;
        let group = self
            .groups
            .iter_mut()
            .find(|group| group.id() == group_id)
            .ok_or(Error::UnknownGroup)?;
        let current = group.metadata()?;
        authorize_membership(&current, &actor)?;
        refuse_banned_packages(device, &current, packages, profiles)?;
        let staged = (|| {
            let before = group.members()?;
            let (membership_commit, welcome) = group.add(
                device,
                &packages
                    .iter()
                    .map(|(_, package)| package.clone())
                    .collect::<Vec<_>>(),
                profiles,
            )?;
            let target = added_peer(group, &before)?;
            let metadata = metadata_with_added(current, &target, &actor, via_link)?;
            let metadata_commit = group.set_metadata(device, &metadata)?;
            let deliveries = addition_deliveries(
                group,
                packages,
                &membership_commit,
                &welcome,
                &metadata_commit,
            )?;
            let writes = prepare(&self.store, deliveries, EnvelopeClass::Message, seal_key)?;
            let event = added_event(&metadata, actor.clone(), target)?;
            self.store.stage_group_metadata(
                &metadata,
                Some(&event),
                &device.seal(seal_key)?,
                &writes,
                join_request,
            )?;
            Ok(writes)
        })();
        if staged.is_err() {
            self.device = None;
            self.groups.clear();
        }
        staged
    }

    /// Remove another ordinary member and commit their Removed metadata to the remaining devices.
    ///
    /// # Errors
    /// Returns unauthorized, unknown-group, invalidated-device, profile/MLS or storage errors.
    pub fn remove_group_member(
        &mut self,
        group_id: &[u8],
        target: &str,
        profiles: &[VerifiedProfile],
        seal_key: &[u8; 32],
    ) -> Result<Vec<crate::PreparedEnvelope>, Error> {
        let actor = self.store.owner_peer_id().to_owned();
        let device = self.device.as_ref().ok_or(Error::Invalidated)?;
        let group = self
            .groups
            .iter_mut()
            .find(|group| group.id() == group_id)
            .ok_or(Error::UnknownGroup)?;
        let current = group.metadata()?;
        authorize_membership(&current, &actor)?;
        let target_member = current
            .members
            .iter()
            .find(|member| {
                member.peer_id == target && member.state == i32::from(GroupState::Member)
            })
            .ok_or(Error::Mls(dyapp_messaging::mls::Error::Unexpected))?;
        if target == actor || target_member.role == i32::from(GroupRole::Owner) {
            return Err(Error::UnauthorizedGroup);
        }
        let staged = (|| {
            let (metadata, deliveries) = removal_commit(
                group,
                device,
                target,
                current,
                GroupState::Removed,
                profiles,
            )?;
            let writes = prepare(&self.store, deliveries, EnvelopeClass::Message, seal_key)?;
            let event = membership_event(
                &metadata,
                crate::store::groups::GROUP_EVENT_MEMBER_REMOVED,
                actor.clone(),
                Some(target.to_owned()),
            )?;
            self.store.stage_group_metadata(
                &metadata,
                Some(&event),
                &device.seal(seal_key)?,
                &writes,
                None,
            )?;
            Ok(writes)
        })();
        if staged.is_err() {
            self.device = None;
            self.groups.clear();
        }
        staged
    }

    /// Ban another identity, preserving its Banned history and blocking later readmission.
    ///
    /// # Errors
    /// Returns unauthorized, unknown-group, invalidated-device, profile/MLS or storage errors.
    pub fn ban_group_member(
        &mut self,
        group_id: &[u8],
        target: &str,
        profiles: &[VerifiedProfile],
        seal_key: &[u8; 32],
    ) -> Result<Vec<crate::PreparedEnvelope>, Error> {
        let actor = self.store.owner_peer_id().to_owned();
        let device = self.device.as_ref().ok_or(Error::Invalidated)?;
        let group = self
            .groups
            .iter_mut()
            .find(|group| group.id() == group_id)
            .ok_or(Error::UnknownGroup)?;
        let current = group.metadata()?;
        authorize_owner(&current, &actor)?;
        let target_member = current
            .members
            .iter()
            .find(|member| {
                member.peer_id == target && member.state == i32::from(GroupState::Member)
            })
            .ok_or(Error::Mls(dyapp_messaging::mls::Error::Unexpected))?;
        if target == actor || target_member.role == i32::from(GroupRole::Owner) {
            return Err(Error::UnauthorizedGroup);
        }
        let staged = (|| {
            let (metadata, deliveries) =
                removal_commit(group, device, target, current, GroupState::Banned, profiles)?;
            let writes = prepare(&self.store, deliveries, EnvelopeClass::Message, seal_key)?;
            let event = banned_event(&metadata, actor, target)?;
            self.store.stage_group_metadata(
                &metadata,
                Some(&event),
                &device.seal(seal_key)?,
                &writes,
                None,
            )?;
            Ok(writes)
        })();
        if staged.is_err() {
            self.device = None;
            self.groups.clear();
        }
        staged
    }

    /// Change one current member between Admin and Member in a single owner-only metadata Commit.
    ///
    /// # Errors
    /// Returns unauthorized, unknown-group, invalidated-device, profile/MLS or storage errors.
    pub fn set_group_member_role(
        &mut self,
        group_id: &[u8],
        target: &str,
        role: GroupRole,
        seal_key: &[u8; 32],
    ) -> Result<Vec<crate::PreparedEnvelope>, Error> {
        let actor = self.store.owner_peer_id().to_owned();
        let device = self.device.as_ref().ok_or(Error::Invalidated)?;
        let group = self
            .groups
            .iter_mut()
            .find(|group| group.id() == group_id)
            .ok_or(Error::UnknownGroup)?;
        let current = group.metadata()?;
        authorize_owner(&current, &actor)?;
        let metadata = metadata_with_role(current, target, role)?;
        let staged = (|| {
            let commit = group.set_metadata(device, &metadata)?;
            let deliveries = chat::to_members(group, &commit)?;
            let writes = prepare(&self.store, deliveries, EnvelopeClass::Message, seal_key)?;
            self.store.stage_group_metadata(
                &metadata,
                None,
                &device.seal(seal_key)?,
                &writes,
                None,
            )?;
            Ok(writes)
        })();
        if staged.is_err() {
            self.device = None;
            self.groups.clear();
        }
        staged
    }

    /// Apply one membership or metadata Commit and persist its current projection when available.
    ///
    /// # Errors
    /// Returns unknown-group, invalidated-device, profile/MLS validation or storage errors.
    pub fn apply_group_commit(
        &mut self,
        group_id: &[u8],
        commit: &[u8],
        profiles: &[VerifiedProfile],
        seal_key: &[u8; 32],
    ) -> Result<(), Error> {
        let device = self.device.as_ref().ok_or(Error::Invalidated)?;
        let group = self
            .groups
            .iter_mut()
            .find(|group| group.id() == group_id)
            .ok_or(Error::UnknownGroup)?;
        let staged = apply_commit(group, device, &mut self.store, commit, profiles, seal_key);
        if staged.is_err() {
            self.device = None;
            self.groups.clear();
        }
        staged
    }

    /// Join a Welcome and apply its following metadata Commit before persisting the group.
    ///
    /// # Errors
    /// Returns invalidated-device, profile/MLS validation, unexpected-content or storage errors.
    pub fn join_group(
        &mut self,
        welcome: &[u8],
        metadata_commit: &[u8],
        profiles: &[VerifiedProfile],
        seal_key: &[u8; 32],
    ) -> Result<Vec<u8>, Error> {
        let device = self.device.as_ref().ok_or(Error::Invalidated)?;
        let staged = (|| {
            let mut group = device.join(welcome, profiles)?;
            if !matches!(
                group.process(device, metadata_commit, profiles)?,
                Received::Commit { .. }
            ) {
                return Err(Error::Mls(dyapp_messaging::mls::Error::Unexpected));
            }
            let metadata = group.metadata()?;
            let event = creation_event(&metadata)?;
            self.store.stage_group_metadata(
                &metadata,
                Some(&event),
                &device.seal(seal_key)?,
                &[],
                None,
            )?;
            Ok(group)
        })();
        match staged {
            Ok(group) => {
                let id = group.id().to_vec();
                self.groups.push(group);
                Ok(id)
            }
            Err(error) => {
                self.device = None;
                self.groups.clear();
                Err(error)
            }
        }
    }
}
