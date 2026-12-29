use super::*;

fn current_metadata(group: &MlsGroup) -> Result<Option<GroupMetadata>, Error> {
    let Some(extension) = group.extensions().unknown(GROUP_METADATA_EXTENSION) else {
        return Ok(None);
    };
    let metadata = GroupMetadata::decode(extension.0.as_slice())
        .map_err(|_| Error::Metadata("cannot decode"))?;
    metadata::validate_metadata(&metadata, metadata.epoch, group.group_id().as_slice())?;
    Ok(Some(metadata))
}

fn owner_only_change(current: &GroupMetadata, proposed: &GroupMetadata) -> bool {
    proposed.members.iter().any(|member| {
        let previous = current
            .members
            .iter()
            .find(|previous| previous.peer_id == member.peer_id);
        previous.map_or(member.role != i32::from(GroupRole::Member), |previous| {
            previous.role != member.role
                || (previous.state != member.state
                    && (previous.state == i32::from(GroupState::Banned)
                        || member.state == i32::from(GroupState::Banned)))
        })
    })
}

fn proposed_metadata(commit: &StagedCommit) -> Result<GroupMetadata, Error> {
    commit
        .queued_proposals()
        .find_map(|proposal| match proposal.proposal() {
            Proposal::GroupContextExtensions(change) => change
                .extensions()
                .unknown(GROUP_METADATA_EXTENSION)
                .map(|extension| GroupMetadata::decode(extension.0.as_slice())),
            _ => None,
        })
        .ok_or(Error::Credential)?
        .map_err(|_| Error::Metadata("cannot decode"))
}

impl Group {
    pub(super) fn commit_sender(
        &self,
        sender: &Sender,
        profiles: &[VerifiedProfile],
    ) -> Result<String, Error> {
        let Sender::Member(index) = sender else {
            return Err(Error::Unexpected);
        };
        let member = self.group.member_at(*index).ok_or(Error::Credential)?;
        verify_member(&member.credential, &member.signature_key, profiles)
    }

    pub(super) fn authorize_commit(
        &self,
        commit: &StagedCommit,
        sender: &Sender,
        changes_extensions: bool,
        profiles: &[VerifiedProfile],
    ) -> Result<(), Error> {
        check_commit_extensions(
            changes_extensions,
            commit,
            self.epoch(),
            self.id(),
            self.group.extensions(),
        )?;
        let Some(current) = current_metadata(&self.group)? else {
            return Ok(());
        };
        let membership =
            commit.add_proposals().next().is_some() || commit.remove_proposals().next().is_some();
        if !membership && !changes_extensions {
            return Ok(());
        }
        let peer_id = self.commit_sender(sender, profiles)?;
        let actor = current
            .members
            .iter()
            .find(|member| {
                member.peer_id == peer_id && member.state == i32::from(GroupState::Member)
            })
            .ok_or(Error::Credential)?;
        let role = GroupRole::try_from(actor.role).map_err(|_| Error::Credential)?;
        if role == GroupRole::Member {
            return Err(Error::Credential);
        }
        if changes_extensions
            && role != GroupRole::Owner
            && owner_only_change(&current, &proposed_metadata(commit)?)
        {
            return Err(Error::Credential);
        }
        Ok(())
    }
}
