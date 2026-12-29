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
    Ok(crate::store::groups::GroupEvent {
        event_order: 0,
        group_id: group.group_id.clone(),
        epoch: group.epoch,
        kind: crate::store::groups::GROUP_EVENT_CREATED,
        actor,
        target: None,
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
            self.store
                .stage_group_metadata(&metadata, &event, &device.seal(seal_key)?, &writes)?;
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
            self.store
                .stage_group_metadata(&metadata, &event, &device.seal(seal_key)?, &[])?;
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
