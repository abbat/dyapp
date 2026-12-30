use super::group_membership::prepared_writes;
use super::{failed, ChatSession};
use crate::{CoreError, GroupWrite};
use dyapp_client::session::{GroupInvite as ClientInvite, GroupJoinRequest as ClientJoinRequest};
use std::sync::Arc;

/// A versioned invite link and its secret, kept inside the native object.
#[derive(uniffi::Object)]
pub struct GroupInvite(ClientInvite);

#[uniffi::export]
impl GroupInvite {
    /// Decode and validate a versioned invite link.
    ///
    /// # Errors
    /// Returns an invalid invite representation error.
    #[uniffi::constructor]
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn decode(value: String) -> Result<Arc<Self>, CoreError> {
        Ok(Arc::new(Self(
            ClientInvite::decode(&value).map_err(failed)?,
        )))
    }

    /// Encode the versioned invite link without logging it.
    #[must_use]
    pub fn encode(&self) -> String {
        self.0.encode()
    }
}

/// An authenticated request to join a group through an invite link.
#[derive(uniffi::Object)]
pub struct GroupJoinRequest(pub(crate) ClientJoinRequest);

#[uniffi::export]
impl GroupJoinRequest {
    /// Peer ID of the prospective member.
    #[must_use]
    pub fn requester(&self) -> String {
        self.0.requester.clone()
    }

    /// Stable 16-byte join-request identifier.
    #[must_use]
    pub fn request_id(&self) -> Vec<u8> {
        self.0.request_id.to_vec()
    }

    /// `OpenMLS` group identifier.
    #[must_use]
    pub fn group_id(&self) -> Vec<u8> {
        self.0.group_id.clone()
    }

    /// Invite link identifier.
    #[must_use]
    pub fn link_id(&self) -> Vec<u8> {
        self.0.link_id.to_vec()
    }

    /// Group epoch at which the invite was created.
    #[must_use]
    pub fn created_epoch(&self) -> u64 {
        self.0.created_epoch
    }

    /// Requester's device mailbox key.
    #[must_use]
    pub fn device(&self) -> Vec<u8> {
        self.0.device.to_vec()
    }

    /// Authentication proof bytes for the join request.
    #[must_use]
    pub fn proof(&self) -> Vec<u8> {
        self.0.proof.to_vec()
    }
}

fn id32(value: &[u8]) -> Result<[u8; 32], CoreError> {
    value
        .try_into()
        .map_err(|_| CoreError::Failed("device".into()))
}

fn id16(value: &[u8]) -> Result<[u8; 16], CoreError> {
    value
        .try_into()
        .map_err(|_| CoreError::Failed("requestId".into()))
}

#[uniffi::export]
impl ChatSession {
    /// Create and seal a bounded invite link for an owner/admin.
    ///
    /// # Errors
    /// Returns unknown-group, unauthorized, storage, random-source or sealing errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn create_group_invite(
        &self,
        group_id: Vec<u8>,
        expires_at_ms: Option<i64>,
        max_uses: Option<u32>,
        approval: bool,
    ) -> Result<Arc<GroupInvite>, CoreError> {
        let mut session = self.session.lock().map_err(failed)?;
        let invite = session
            .create_group_invite(&group_id, expires_at_ms, max_uses, approval, &self.seal_key)
            .map_err(failed)?;
        Ok(Arc::new(GroupInvite(invite)))
    }

    /// Prepare a durable join request for the invite creator's devices.
    ///
    /// # Errors
    /// Returns unknown-owner, device-binding, storage or sealing errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn prepare_group_join_request(
        &self,
        invite: Arc<GroupInvite>,
        requester: String,
        device: Vec<u8>,
        request_id: Vec<u8>,
        profile_records: Vec<Vec<u8>>,
    ) -> Result<Arc<GroupJoinRequest>, CoreError> {
        let profiles = crate::mls::verified(&profile_records)?;
        let mut session = self.session.lock().map_err(failed)?;
        let request = invite
            .0
            .join_request(&requester, id32(&device)?, id16(&request_id)?, &profiles)
            .map_err(failed)?;
        let _ = session
            .prepare_group_join_request(
                &invite.0,
                &requester,
                id32(&device)?,
                id16(&request_id)?,
                &profiles,
                &self.seal_key,
            )
            .map_err(failed)?;
        Ok(Arc::new(GroupJoinRequest(request)))
    }

    /// Read pending join requests in deterministic group/requester/ID order.
    ///
    /// # Errors
    /// Returns storage or malformed-pending-request errors.
    pub fn pending_group_join_requests(&self) -> Result<Vec<Arc<GroupJoinRequest>>, CoreError> {
        let session = self.session.lock().map_err(failed)?;
        let requests = session.pending_group_join_requests().map_err(failed)?;
        Ok(requests
            .into_iter()
            .map(|request| Arc::new(GroupJoinRequest(request)))
            .collect())
    }

    /// Approve a verified join request and return its Welcome and Commit writes.
    ///
    /// # Errors
    /// Returns unauthorized, replay, unknown-group, profile/MLS validation or storage errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn approve_group_join_request(
        &self,
        request: Arc<GroupJoinRequest>,
        members: Vec<crate::GroupMemberInput>,
        profile_records: Vec<Vec<u8>>,
    ) -> Result<Vec<Arc<GroupWrite>>, CoreError> {
        let profiles = crate::mls::verified(&profile_records)?;
        let packages = members
            .into_iter()
            .map(|member| (member.mailbox, member.key_package))
            .collect::<Vec<_>>();
        let mut session = self.session.lock().map_err(failed)?;
        let writes = session
            .approve_group_join_request(&request.0, &packages, &profiles, &self.seal_key)
            .map_err(failed)?;
        Ok(prepared_writes(writes))
    }

    /// Submit exact durable writes through the active network.
    ///
    /// # Errors
    /// Returns missing-network, storage, MLS or delivery errors.
    #[expect(
        clippy::await_holding_lock,
        reason = "the durable session lock must cover staged writes and their network completion"
    )]
    pub fn submit_group_writes(&self, writes: Vec<Arc<GroupWrite>>) -> Result<(), CoreError> {
        self.runtime.block_on(async {
            let active =
                dyapp_identity::network::load(&self.dir, dyapp_identity::network::Settings::Active)
                    .map_err(failed)?
                    .ok_or_else(|| CoreError::Failed("notConnected".into()))?;
            let mut node = crate::profile_network::connect_at(&self.dir, &active).await?;
            let writes = writes
                .into_iter()
                .map(|write| write.write.clone())
                .collect();
            let mut session = self.session.lock().map_err(failed)?;
            session
                .submit_group_writes(std::slice::from_mut(&mut node), writes, &self.seal_key)
                .await
                .map_err(failed)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invite_wrapper_roundtrip() {
        let invite = GroupInvite(ClientInvite {
            group_id: vec![7; 16],
            link_id: [8; 16],
            creator: "ab".repeat(32),
            secret: [9; 32],
            created_epoch: 4,
            expires_at_ms: Some(1_700_000_000_000),
            max_uses: Some(3),
            approval: true,
        });
        let decoded = GroupInvite::decode(invite.encode()).unwrap();
        assert_eq!(decoded.encode(), invite.encode());
    }
}
