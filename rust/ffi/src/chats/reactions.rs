//! Authenticated reaction submission through the shared native session.
use super::{failed, ChatSession, ChatSubmission};
use crate::profile_network::{active_network, connect_at, on_network_stack};
use crate::CoreError;
use dyapp_client::session::Session;

#[uniffi::export]
impl ChatSession {
    /// Add or remove one reaction and return its committed delivery outcome.
    ///
    /// # Errors
    /// Returns target/preflight/staging errors or the committed operation's delivery failure.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn submit_reaction(
        &self,
        group_id: Vec<u8>,
        target_author: String,
        message_id: Vec<u8>,
        emoji: String,
        removed: bool,
    ) -> Result<ChatSubmission, CoreError> {
        let target: [u8; 16] = message_id
            .try_into()
            .map_err(|_| CoreError::Failed("messageId".into()))?;
        let mut guard = self.session.lock().map_err(failed)?;
        let session: &mut Session = &mut guard;
        let network = active_network(&self.dir)?;
        on_network_stack(|| {
            self.runtime.block_on(async {
                let mut node = connect_at(&self.dir, &network).await?;
                Ok(session
                    .submit_reaction(
                        std::slice::from_mut(&mut node),
                        &group_id,
                        &target_author,
                        target,
                        &emoji,
                        removed,
                        &self.seal_key,
                    )
                    .await?
                    .into())
            })
        })
    }

    /// Add or remove one reaction only after all required node writes are accepted.
    ///
    /// # Errors
    /// Returns target/preflight/staging errors or the committed operation's delivery failure.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn send_reaction(
        &self,
        group_id: Vec<u8>,
        target_author: String,
        message_id: Vec<u8>,
        emoji: String,
        removed: bool,
    ) -> Result<Vec<u8>, CoreError> {
        self.submit_reaction(group_id, target_author, message_id, emoji, removed)?
            .into_accepted()
    }
}
