//! Typed group projections and membership lifecycle over the bound chat session.

use super::{failed, ChatSession};
use crate::{
    CoreError, GroupCreation, GroupMemberInput, GroupMemberView, GroupRole, GroupView, GroupWrite,
};
use std::sync::Arc;

type MemberPackages = Vec<(Vec<u8>, Vec<u8>)>;

fn member_inputs(values: Vec<GroupMemberInput>) -> Result<MemberPackages, CoreError> {
    values
        .into_iter()
        .map(|value| {
            if value.mailbox.len() == 32 {
                Ok((value.mailbox, value.key_package))
            } else {
                Err(CoreError::Failed("mailbox".into()))
            }
        })
        .collect()
}

pub(crate) fn prepared_writes(values: Vec<dyapp_client::PreparedEnvelope>) -> Vec<Arc<GroupWrite>> {
    values.into_iter().map(GroupWrite::new).collect()
}

pub(crate) fn check_group_id(group_id: &[u8]) -> Result<(), CoreError> {
    if group_id.len() == 16 {
        Ok(())
    } else {
        Err(CoreError::Failed("groupId".into()))
    }
}

#[uniffi::export]
impl ChatSession {
    /// Read one authoritative group projection.
    ///
    /// # Errors
    /// Returns `groupId` for a non-32-byte ID, or session lock/storage errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn group(&self, group_id: Vec<u8>) -> Result<Option<GroupView>, CoreError> {
        check_group_id(&group_id)?;
        let session = self.session.lock().map_err(failed)?;
        session
            .store()
            .group(&group_id)
            .map(|group| group.map(GroupView::from))
            .map_err(failed)
    }

    /// Read all groups within the shared bounded result budget.
    ///
    /// # Errors
    /// Returns session lock, storage or result-budget errors.
    pub fn groups(&self) -> Result<Vec<GroupView>, CoreError> {
        let session = self.session.lock().map_err(failed)?;
        session
            .store()
            .groups()
            .map(|groups| groups.into_iter().map(GroupView::from).collect())
            .map_err(failed)
    }

    /// Read one group's members in peer order.
    ///
    /// # Errors
    /// Returns `groupId` for a non-32-byte ID, or session lock/storage errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn group_members(&self, group_id: Vec<u8>) -> Result<Vec<GroupMemberView>, CoreError> {
        check_group_id(&group_id)?;
        let session = self.session.lock().map_err(failed)?;
        session
            .store()
            .group_members(&group_id)
            .map(|members| members.into_iter().map(GroupMemberView::from).collect())
            .map_err(failed)
    }
}

#[uniffi::export]
impl ChatSession {
    /// Create a group and return its ID and durable personal-mailbox writes.
    ///
    /// # Errors
    /// Returns `mailbox` for an invalid mailbox, profile verification, authorization, MLS or storage errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn create_group(
        &self,
        name: String,
        description: String,
        members: Vec<GroupMemberInput>,
        profile_records: Vec<Vec<u8>>,
    ) -> Result<GroupCreation, CoreError> {
        let members = member_inputs(members)?;
        let profiles = crate::mls::verified(&profile_records)?;
        let mut session = self.session.lock().map_err(failed)?;
        let (group_id, writes) = session
            .create_group(&name, &description, &members, &profiles, &self.seal_key)
            .map_err(failed)?;
        check_group_id(&group_id)?;
        Ok(GroupCreation {
            group_id,
            writes: prepared_writes(writes),
        })
    }

    /// Join a Welcome and its following metadata Commit.
    ///
    /// # Errors
    /// Returns profile verification, MLS, storage or group-ID errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn join_group(
        &self,
        welcome: Vec<u8>,
        metadata_commit: Vec<u8>,
        profile_records: Vec<Vec<u8>>,
    ) -> Result<Vec<u8>, CoreError> {
        let profiles = crate::mls::verified(&profile_records)?;
        let mut session = self.session.lock().map_err(failed)?;
        let group_id = session
            .join_group(&welcome, &metadata_commit, &profiles, &self.seal_key)
            .map_err(failed)?;
        check_group_id(&group_id)?;
        Ok(group_id)
    }

    /// Apply one membership or metadata Commit and persist its current projection.
    ///
    /// # Errors
    /// Returns `groupId` for a non-16-byte ID, profile verification, replay, authorization, MLS or storage errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn apply_group_commit(
        &self,
        group_id: Vec<u8>,
        commit: Vec<u8>,
        profile_records: Vec<Vec<u8>>,
    ) -> Result<(), CoreError> {
        check_group_id(&group_id)?;
        let profiles = crate::mls::verified(&profile_records)?;
        let mut session = self.session.lock().map_err(failed)?;
        session
            .apply_group_commit(&group_id, &commit, &profiles, &self.seal_key)
            .map_err(failed)
    }
}

#[uniffi::export]
impl ChatSession {
    /// Add one identity's devices as a current owner/admin.
    ///
    /// # Errors
    /// Returns `groupId` or `mailbox` for invalid input, authorization, profile, MLS or storage errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn add_group_member(
        &self,
        group_id: Vec<u8>,
        members: Vec<GroupMemberInput>,
        profile_records: Vec<Vec<u8>>,
    ) -> Result<Vec<Arc<GroupWrite>>, CoreError> {
        check_group_id(&group_id)?;
        let members = member_inputs(members)?;
        let profiles = crate::mls::verified(&profile_records)?;
        let mut session = self.session.lock().map_err(failed)?;
        session
            .add_group_member(&group_id, &members, &profiles, &self.seal_key)
            .map(prepared_writes)
            .map_err(failed)
    }

    /// Remove another ordinary member and preserve Removed history.
    ///
    /// # Errors
    /// Returns `groupId` for an invalid ID, authorization, profile, MLS or storage errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn remove_group_member(
        &self,
        group_id: Vec<u8>,
        target: String,
        profile_records: Vec<Vec<u8>>,
    ) -> Result<Vec<Arc<GroupWrite>>, CoreError> {
        check_group_id(&group_id)?;
        let profiles = crate::mls::verified(&profile_records)?;
        let mut session = self.session.lock().map_err(failed)?;
        session
            .remove_group_member(&group_id, &target, &profiles, &self.seal_key)
            .map(prepared_writes)
            .map_err(failed)
    }

    /// Ban another identity and block later readmission.
    ///
    /// # Errors
    /// Returns `groupId` for an invalid ID, authorization, profile, MLS or storage errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn ban_group_member(
        &self,
        group_id: Vec<u8>,
        target: String,
        profile_records: Vec<Vec<u8>>,
    ) -> Result<Vec<Arc<GroupWrite>>, CoreError> {
        check_group_id(&group_id)?;
        let profiles = crate::mls::verified(&profile_records)?;
        let mut session = self.session.lock().map_err(failed)?;
        session
            .ban_group_member(&group_id, &target, &profiles, &self.seal_key)
            .map(prepared_writes)
            .map_err(failed)
    }

    /// Change a current member between Admin and Member as the owner.
    ///
    /// # Errors
    /// Returns `groupId` for an invalid ID, authorization, MLS or storage errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn set_group_member_role(
        &self,
        group_id: Vec<u8>,
        target: String,
        role: GroupRole,
    ) -> Result<Vec<Arc<GroupWrite>>, CoreError> {
        check_group_id(&group_id)?;
        let mut session = self.session.lock().map_err(failed)?;
        session
            .set_group_member_role(&group_id, &target, role.into(), &self.seal_key)
            .map(prepared_writes)
            .map_err(failed)
    }
}
