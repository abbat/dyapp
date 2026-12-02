//! Bind confirmation, proof and dispatch to the same owner and reviewed fields.
use super::{failed, ChatSession};
use crate::profile_network::{validate_publication_attempt, ProfilePublished};
use crate::profile_publish::{block_at, today};
use crate::{CoreError, PublicProfileDraft};
use dyapp_client::store::ProfilePublication;
use std::sync::Arc;

/// Immutable view of the profile presented for confirmation.
#[derive(uniffi::Object)]
pub struct ProfilePublicationReview(ProfilePublication);

#[uniffi::export]
impl ProfilePublicationReview {
    /// Public fields of this exact review.
    #[must_use]
    pub fn draft(&self) -> PublicProfileDraft {
        PublicProfileDraft::from(self.0.draft())
    }
}

#[uniffi::export]
impl ChatSession {
    /// Capture the saved draft and visibility before presenting the confirmation.
    ///
    /// # Errors
    /// Returns storage or session errors.
    pub fn profile_publication_review(&self) -> Result<Arc<ProfilePublicationReview>, CoreError> {
        let session = self.session.lock().map_err(failed)?;
        let review = session
            .store()
            .prepare_profile_publication(&self.key.identity)
            .map_err(failed)?;
        Ok(Arc::new(ProfilePublicationReview(review)))
    }

    /// Save this explicitly confirmed review before the first proof step.
    ///
    /// # Errors
    /// Returns eligibility, ownership, stale review, session or storage errors.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts retained native object references as owned Arcs"
    )]
    pub fn confirm_profile_publication(
        &self,
        review: Arc<ProfilePublicationReview>,
        attested: bool,
    ) -> Result<Vec<u8>, CoreError> {
        if let Some(reason) = block_at(review.0.draft(), attested, today()?) {
            return Err(CoreError::Failed(format!("blocked: {reason}")));
        }
        let session = self.session.lock().map_err(failed)?;
        let id = session
            .store()
            .confirm_profile_publication_review(&review.0)
            .map_err(failed)?
            .ok_or_else(superseded)?;
        Ok(id.to_vec())
    }

    /// Publish or reconcile only the confirmed job identified by this ID.
    ///
    /// # Errors
    /// Returns invalid ID, stale review, eligibility, storage or network errors.
    pub fn publish_confirmed_profile(&self, id: Vec<u8>) -> Result<ProfilePublished, CoreError> {
        let id = id
            .try_into()
            .map_err(|_| CoreError::Failed("invalidPublicationId".into()))?;
        let mut session = self.session.lock().map_err(failed)?;
        let attempt = session
            .store()
            .prepare_pending_profile_publication(&self.key.identity, id)
            .map_err(failed)?
            .ok_or_else(superseded)?;
        validate_publication_attempt(&attempt, true)?;
        self.publish_prepared_profile(&mut session, attempt)
    }
}

fn superseded() -> CoreError {
    CoreError::Failed("publicationSuperseded".into())
}
