//! Profile sharing uses core admission in the same session that commits the ordinary link text.
use super::{failed, listed_own, ChatRow, ChatSession, ChatState, ChatSubmission};
use crate::profile_network::{active_network, connect_at, on_network_stack};
use crate::CoreError;
use dyapp_client::session::{Error, Session};

/// Filter the caller's local chat snapshot without storage or network access.
#[uniffi::export]
#[must_use]
#[expect(
    clippy::needless_pass_by_value,
    reason = "UniFFI lifts owned arguments"
)]
pub fn eligible_profile_share_rows(rows: Vec<ChatRow>, shared_peer: String) -> Vec<ChatRow> {
    rows.into_iter()
        .filter(|row| {
            dyapp_client::session::profile_share_target(
                row.state == ChatState::Open,
                &row.peer_id,
                &shared_peer,
            )
        })
        .collect()
}

fn share_error(error: Error) -> CoreError {
    match error {
        Error::InvalidProfileShare => failed("invalidTarget"),
        Error::Store(dyapp_client::store::Error::BlockedPeer) => failed("blocked"),
        error => failed(error),
    }
}

#[uniffi::export]
impl ChatSession {
    /// Share a profile only into a distinct, unblocked, existing open pair.
    /// Queued delivery retains the committed ID and bytes; never resubmit it as generic text.
    ///
    /// # Errors
    /// Returns invalidTarget, blocked, unpublished or underlying storage/network failures before
    /// commitment. An established eligible pair can queue without an active network.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn submit_profile_share(
        &self,
        peer_id: String,
        shared_peer_id: String,
    ) -> Result<ChatSubmission, CoreError> {
        let mut guard = self.session.lock().map_err(failed)?;
        let session: &mut Session = &mut guard;
        session
            .prepare_profile_share(&peer_id, &shared_peer_id)
            .map_err(share_error)?;
        let own = listed_own(session, &self.key.identity)?;
        let network = active_network(&self.dir);
        on_network_stack(|| {
            self.runtime.block_on(async {
                let connected = async { connect_at(&self.dir, &network?).await }.await;
                let Ok(mut node) = connected else {
                    return session
                        .submit_established_profile_share(
                            &mut [],
                            &peer_id,
                            &shared_peer_id,
                            &self.seal_key,
                        )
                        .await
                        .map(ChatSubmission::from)
                        .map_err(share_error);
                };
                let peer =
                    crate::profile_network::fetch_profile(&self.dir, &mut node, &peer_id).await?;
                session
                    .submit_profile_share_to(
                        std::slice::from_mut(&mut node),
                        &[own, peer],
                        &shared_peer_id,
                        &self.seal_key,
                    )
                    .await
                    .map(ChatSubmission::from)
                    .map_err(share_error)
            })
        })
    }
}
