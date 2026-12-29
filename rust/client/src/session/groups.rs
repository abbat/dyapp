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
        epoch: 1,
        name: name.to_owned(),
        description: description.to_owned(),
        permissions: GROUP_PERMISSIONS_MASK,
        members,
        avatar: None,
        pinned_author: None,
        pinned_message: None,
    })
}

fn authorize_add(metadata: &GroupMetadata, actor: &str) -> Result<(), Error> {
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
) -> Result<GroupMetadata, Error> {
    metadata.epoch =
        metadata
            .epoch
            .checked_add(2)
            .ok_or(Error::Mls(dyapp_messaging::mls::Error::Metadata(
                "epoch overflow",
            )))?;
    metadata.members.push(member(
        target.to_owned(),
        GroupRole::Member,
        metadata.epoch,
        Some(actor.to_owned()),
    ));
    Ok(metadata)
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

fn added_event(
    store: &crate::store::Store,
    metadata: &GroupMetadata,
) -> Result<Option<crate::store::groups::GroupEvent>, Error> {
    let current = store.group_members(&metadata.group_id)?;
    let added = metadata
        .members
        .iter()
        .filter(|member| {
            member.state == i32::from(GroupState::Member)
                && !current.iter().any(|known| known.peer_id == member.peer_id)
        })
        .collect::<Vec<_>>();
    if added.is_empty() {
        return Ok(None);
    }
    if added.len() != 1 {
        return Err(Error::Mls(dyapp_messaging::mls::Error::Unexpected));
    }
    let target = added.first().map(|member| member.peer_id.clone());
    let actor = added
        .first()
        .and_then(|member| member.added_by.clone())
        .ok_or(Error::Mls(dyapp_messaging::mls::Error::Unexpected))?;
    membership_event(
        metadata,
        crate::store::groups::GROUP_EVENT_MEMBER_ADDED,
        actor,
        target,
    )
    .map(Some)
}

fn stage_current_metadata(
    group: &dyapp_messaging::mls::Group,
    device: &dyapp_messaging::mls::Device,
    store: &mut crate::store::Store,
    seal_key: &[u8; 32],
) -> Result<(), Error> {
    let Some(metadata) = group.metadata_if_current()? else {
        store.stage_outbound(&device.seal(seal_key)?, &[])?;
        return Ok(());
    };
    let event = added_event(store, &metadata)?;
    store.stage_group_metadata(&metadata, event.as_ref(), &device.seal(seal_key)?, &[])?;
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
    if group.process(device, commit, profiles)? != Received::Commit {
        return Err(Error::Mls(dyapp_messaging::mls::Error::Unexpected));
    }
    stage_current_metadata(group, device, store, seal_key)
}

impl Session {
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
        let actor = self.store.owner_peer_id().to_owned();
        let device = self.device.as_ref().ok_or(Error::Invalidated)?;
        let group = self
            .groups
            .iter_mut()
            .find(|group| group.id() == group_id)
            .ok_or(Error::UnknownGroup)?;
        let current = group.metadata()?;
        authorize_add(&current, &actor)?;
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
            let metadata = metadata_with_added(current, &target, &actor)?;
            let metadata_commit = group.set_metadata(device, &metadata)?;
            let deliveries = addition_deliveries(
                group,
                packages,
                &membership_commit,
                &welcome,
                &metadata_commit,
            )?;
            let writes = prepare(&self.store, deliveries, EnvelopeClass::Message, seal_key)?;
            let event = membership_event(
                &metadata,
                crate::store::groups::GROUP_EVENT_MEMBER_ADDED,
                actor.clone(),
                Some(target),
            )?;
            self.store.stage_group_metadata(
                &metadata,
                Some(&event),
                &device.seal(seal_key)?,
                &writes,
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
            if group.process(device, metadata_commit, profiles)? != Received::Commit {
                return Err(Error::Mls(dyapp_messaging::mls::Error::Unexpected));
            }
            let metadata = group.metadata()?;
            let event = creation_event(&metadata)?;
            self.store.stage_group_metadata(
                &metadata,
                Some(&event),
                &device.seal(seal_key)?,
                &[],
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
