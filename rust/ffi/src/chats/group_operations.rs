use super::group_membership::check_group_id;
use super::{failed, listed_own, ChatSession};
use crate::chats::group_invites::GroupJoinRequest;
use crate::profile_network::{active_network, connect_at, on_network_stack};
use crate::{CoreError, GroupRole};
use dyapp_client::session::{GroupInvite, Session};
use dyapp_client::{chat, Node};
use dyapp_profile::VerifiedProfile;
use std::sync::Arc;

async fn group_profiles(
    dir: &std::path::Path,
    session: &Session,
    identity: &dyapp_identity::Identity,
    node: &mut Node,
    peers: Vec<String>,
) -> Result<Vec<VerifiedProfile>, CoreError> {
    let own = listed_own(session, identity)?;
    let mut profiles = vec![own];
    for peer in peers {
        if profiles.iter().any(|profile| profile.peer_id == peer) {
            continue;
        }
        profiles.push(crate::profile_network::fetch_profile(dir, node, &peer).await?);
    }
    Ok(profiles)
}

fn own_mailbox(session: &Session) -> Result<Vec<u8>, CoreError> {
    chat::device_mailbox(&session.certificate().map_err(failed)?).map_err(failed)
}

fn member_peers(
    session: &Session,
    group_id: &[u8],
    additional: &str,
) -> Result<Vec<String>, CoreError> {
    check_group_id(group_id)?;
    let mut peers = session
        .store()
        .group_members(group_id)
        .map_err(failed)?
        .into_iter()
        .map(|member| member.peer_id)
        .collect::<Vec<_>>();
    if !peers.iter().any(|peer| peer == additional) {
        peers.push(additional.to_owned());
    }
    Ok(peers)
}

fn target_profile(
    profiles: &[VerifiedProfile],
    peer_id: &str,
) -> Result<VerifiedProfile, CoreError> {
    profiles
        .iter()
        .find(|profile| profile.peer_id == peer_id)
        .ok_or_else(|| CoreError::Failed("unknownPeer".into()))
        .cloned()
}
#[uniffi::export]
impl ChatSession {
    /// Create a group from fresh verified profiles and submit its durable writes.
    ///
    /// # Errors
    /// Returns unpublished-device, network, profile, `KeyPackage`, MLS, storage or delivery errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn create_group_and_submit(
        &self,
        name: String,
        description: String,
        members: Vec<String>,
    ) -> Result<Vec<u8>, CoreError> {
        let mut guard = self.session.lock().map_err(failed)?;
        let session: &mut Session = &mut guard;
        let network = active_network(&self.dir)?;
        on_network_stack(|| {
            self.runtime.block_on(async {
                let mut node = connect_at(&self.dir, &network).await?;
                let profiles =
                    group_profiles(&self.dir, session, &self.key.identity, &mut node, members)
                        .await?;
                let own_mailbox = own_mailbox(session)?;
                let packages = chat::key_packages(&mut node, &own_mailbox, &profiles)
                    .await
                    .map_err(failed)?;
                let (group_id, writes) = session
                    .create_group(&name, &description, &packages, &profiles, &self.seal_key)
                    .map_err(failed)?;
                session
                    .submit_group_writes(std::slice::from_mut(&mut node), writes, &self.seal_key)
                    .await
                    .map_err(failed)?;
                Ok(group_id)
            })
        })
    }

    /// Decode an invite, submit its authenticated join request and return the request ID.
    ///
    /// # Errors
    /// Returns malformed-invite, random-source, unpublished-device, network, profile, storage or
    /// delivery errors. The invite and its secret are never logged.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn join_group_invite(&self, link: String) -> Result<Vec<u8>, CoreError> {
        let invite = GroupInvite::decode(&link).map_err(failed)?;
        let mut request_id = [0; 16];
        getrandom::fill(&mut request_id).map_err(failed)?;
        let mut guard = self.session.lock().map_err(failed)?;
        let session: &mut Session = &mut guard;
        let network = active_network(&self.dir)?;
        on_network_stack(|| {
            self.runtime.block_on(async {
                let mut node = connect_at(&self.dir, &network).await?;
                let profiles = group_profiles(
                    &self.dir,
                    session,
                    &self.key.identity,
                    &mut node,
                    vec![invite.creator.clone()],
                )
                .await?;
                let requester = session.store().owner_peer_id().to_owned();
                let device: [u8; 32] = own_mailbox(session)?
                    .try_into()
                    .map_err(|_| CoreError::Failed("device".into()))?;
                let writes = session
                    .prepare_group_join_request(
                        &invite,
                        &requester,
                        device,
                        request_id,
                        &profiles,
                        &self.seal_key,
                    )
                    .map_err(failed)?;
                session
                    .submit_group_writes(std::slice::from_mut(&mut node), writes, &self.seal_key)
                    .await
                    .map_err(failed)?;
                Ok(request_id.to_vec())
            })
        })
    }

    /// Approve a current pending request using fresh member profiles and submit its writes.
    ///
    /// # Errors
    /// Returns unknown-request, authorization, unpublished-device, network, profile, `KeyPackage`,
    /// MLS, storage or delivery errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn approve_group_join_request_and_submit(
        &self,
        request: Arc<GroupJoinRequest>,
    ) -> Result<(), CoreError> {
        let mut guard = self.session.lock().map_err(failed)?;
        let session: &mut Session = &mut guard;
        let expected = &request.0;
        let current = session
            .pending_group_join_requests()
            .map_err(failed)?
            .into_iter()
            .find(|candidate| {
                candidate.group_id == expected.group_id
                    && candidate.requester == expected.requester
                    && candidate.request_id == expected.request_id
            })
            .ok_or_else(|| CoreError::Failed("unknownJoinRequest".into()))?;
        let peers = member_peers(session, &current.group_id, &current.requester)?;
        let network = active_network(&self.dir)?;
        on_network_stack(|| {
            self.runtime.block_on(async {
                let mut node = connect_at(&self.dir, &network).await?;
                let profiles =
                    group_profiles(&self.dir, session, &self.key.identity, &mut node, peers)
                        .await?;
                let target = target_profile(&profiles, &current.requester)?;
                let packages = chat::key_packages(&mut node, &[], &[target])
                    .await
                    .map_err(failed)?;
                let writes = session
                    .approve_group_join_request(&current, &packages, &profiles, &self.seal_key)
                    .map_err(failed)?;
                session
                    .submit_group_writes(std::slice::from_mut(&mut node), writes, &self.seal_key)
                    .await
                    .map_err(failed)
            })
        })
    }
}

#[derive(Clone, Copy)]
enum MembershipChange {
    Remove,
    Ban,
    Role(GroupRole),
}

impl ChatSession {
    fn change_group_member(
        &self,
        group_id: &[u8],
        target: &str,
        change: MembershipChange,
    ) -> Result<(), CoreError> {
        let mut guard = self.session.lock().map_err(failed)?;
        let session: &mut Session = &mut guard;
        let peers = member_peers(session, group_id, target)?;
        let network = active_network(&self.dir)?;
        on_network_stack(|| {
            self.runtime.block_on(async {
                let mut node = connect_at(&self.dir, &network).await?;
                let profiles =
                    group_profiles(&self.dir, session, &self.key.identity, &mut node, peers)
                        .await?;
                let writes = match change {
                    MembershipChange::Remove => {
                        session.remove_group_member(group_id, target, &profiles, &self.seal_key)
                    }
                    MembershipChange::Ban => {
                        session.ban_group_member(group_id, target, &profiles, &self.seal_key)
                    }
                    MembershipChange::Role(role) => {
                        session.set_group_member_role(group_id, target, role.into(), &self.seal_key)
                    }
                }
                .map_err(failed)?;
                session
                    .submit_group_writes(std::slice::from_mut(&mut node), writes, &self.seal_key)
                    .await
                    .map_err(failed)
            })
        })
    }
}

#[uniffi::export]
impl ChatSession {
    /// Add one identity's devices with fresh profiles and submit the resulting writes.
    ///
    /// # Errors
    /// Returns authorization, unpublished-device, network, profile, `KeyPackage`, MLS, storage or
    /// delivery errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn add_group_member_and_submit(
        &self,
        group_id: Vec<u8>,
        peer_id: String,
    ) -> Result<(), CoreError> {
        let mut guard = self.session.lock().map_err(failed)?;
        let session: &mut Session = &mut guard;
        let peers = member_peers(session, &group_id, &peer_id)?;
        let network = active_network(&self.dir)?;
        on_network_stack(|| {
            self.runtime.block_on(async {
                let mut node = connect_at(&self.dir, &network).await?;
                let profiles =
                    group_profiles(&self.dir, session, &self.key.identity, &mut node, peers)
                        .await?;
                let target = target_profile(&profiles, &peer_id)?;
                let packages = chat::key_packages(&mut node, &[], &[target])
                    .await
                    .map_err(failed)?;
                let writes = session
                    .add_group_member(&group_id, &packages, &profiles, &self.seal_key)
                    .map_err(failed)?;
                session
                    .submit_group_writes(std::slice::from_mut(&mut node), writes, &self.seal_key)
                    .await
                    .map_err(failed)
            })
        })
    }

    /// Remove another ordinary member and submit the membership Commit.
    ///
    /// # Errors
    /// Returns authorization, unpublished-device, network, profile, MLS, storage or delivery errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn remove_group_member_and_submit(
        &self,
        group_id: Vec<u8>,
        target: String,
    ) -> Result<(), CoreError> {
        self.change_group_member(&group_id, &target, MembershipChange::Remove)
    }

    /// Ban another identity as the owner and submit the membership Commit.
    ///
    /// # Errors
    /// Returns authorization, unpublished-device, network, profile, MLS, storage or delivery errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn ban_group_member_and_submit(
        &self,
        group_id: Vec<u8>,
        target: String,
    ) -> Result<(), CoreError> {
        self.change_group_member(&group_id, &target, MembershipChange::Ban)
    }

    /// Change a current member between Admin and Member as the owner and submit the Commit.
    ///
    /// # Errors
    /// Returns authorization, unpublished-device, network, profile, MLS, storage or delivery errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn set_group_member_role_and_submit(
        &self,
        group_id: Vec<u8>,
        target: String,
        role: GroupRole,
    ) -> Result<(), CoreError> {
        self.change_group_member(&group_id, &target, MembershipChange::Role(role))
    }
}
