//! Ordinary field publication uses current verified directory authority, never an editable draft.
use super::{Error, Identity, Node, Session};
use crate::publish;
use crate::store::{ProfilePublication, ProfilePublicationOutcome};

impl Session {
    /// Publish a captured editable-field request using this original device.
    /// The caller applies the shared attestation/age/proof gates to the prepared request first.
    /// Only a genuinely new account with no prior directory can enroll its first device here.
    /// Pending authenticated links complete separately through original-session link recovery.
    ///
    /// # Errors
    /// Refuses wrong owner/device credentials, pending or uncertain enrollment, revoked/missing
    /// authorization and ordinary publication failures. Remote acceptance may precede local failure.
    pub async fn publish_profile(
        &mut self,
        node: &mut Node,
        identity: &Identity,
        device_key: &Identity,
        mut attempt: ProfilePublication,
    ) -> Result<ProfilePublicationOutcome, Error> {
        let certificate = self.certificate()?;
        let device = self.device.as_ref().ok_or(Error::Invalidated)?;
        if self.store.owner_peer_id() != identity.peer_id()
            || certificate.public_key != identity.public_key()
            || device.device_key()? != device_key.public_key()
        {
            return Err(crate::store::Error::WrongIdentity.into());
        }
        let mut scores = self.scores.lock().await;
        let source =
            publish::prepare_fields(&self.store, node, identity, &mut attempt, &mut scores).await?;
        if let Some(source) = source {
            if self.own_device_revoked(&source)? {
                return Err(Error::Revoked);
            }
            if !source.devices.contains(&certificate) {
                return Err(publish::Failure::DirectoryAuthorityRequired.into());
            }
        } else {
            publish::list_device(
                attempt.draft_mut(),
                certificate,
                crate::owner_binding(device_key, &identity.public_key()),
            );
        }
        let outcome = publish::publish_prepared_with_scores(
            &self.store,
            node,
            identity,
            &attempt,
            &mut scores,
        )
        .await?;
        drop(scores);
        self.store.note_device_listed(outcome.published.version)?;
        Ok(outcome)
    }

    /// Publish an additional device belonging to the owner of the disposable UI fixture.
    ///
    /// # Errors
    /// Returns storage, signed directory authority or network publication failures.
    #[cfg(debug_assertions)]
    pub async fn relist_fixture_device(
        &mut self,
        node: &mut Node,
        identity: &Identity,
        certificate: dyapp_identity::SignedRecord,
        binding: dyapp_identity::SignedRecord,
    ) -> Result<ProfilePublicationOutcome, Error> {
        let mut attempt = self.store.prepare_profile_publication(identity)?;
        let mut scores = self.scores.lock().await;
        let source = publish::newest_with_scores(node, identity, &mut scores)
            .await?
            .filter(|profile| !profile.deleted)
            .ok_or(publish::Failure::DirectoryAuthorityRequired)?;
        if self.own_device_revoked(&source)? {
            return Err(Error::Revoked);
        }
        if !source.devices.contains(&self.certificate()?) {
            return Err(publish::Failure::DirectoryAuthorityRequired.into());
        }
        if source.device_owners.contains(&binding) {
            return self
                .store
                .profile_publication_state(identity, &source)
                .map_err(Into::into);
        }
        attempt.directory_from(&source);
        publish::list_device(attempt.draft_mut(), certificate, binding);
        publish::relist_prepared_with_scores(&self.store, node, identity, &attempt, &mut scores)
            .await
            .map_err(Into::into)
    }

    /// Renew published profile photos using this session's media selection state.
    ///
    /// # Errors
    /// Returns stored refresh-state, database, node or missing-local-photo failures.
    pub async fn refresh_profile_photos(
        &mut self,
        node: &mut Node,
        identity: &Identity,
        now: u64,
    ) -> Result<(), publish::Failure> {
        let mut scores = self.scores.lock().await;
        publish::refresh_photos_with_scores(&self.store, node, identity, now, &mut scores).await
    }
}
