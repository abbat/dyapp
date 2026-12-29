//! Typed group projections and membership lifecycle over the bound chat session.

use super::{failed, ChatSession};
use crate::{CoreError, GroupMemberView, GroupView};

pub(crate) fn check_group_id(group_id: &[u8]) -> Result<(), CoreError> {
    if group_id.len() == 32 {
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
