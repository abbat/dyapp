//! Prepared own-publication snapshots and one atomic local completion.
use super::{profile_retention, Error, Store};
use dyapp_identity::{sha256, Identity};
use dyapp_profile::Profile;
use prost::Message;
use rusqlite::{Transaction, TransactionBehavior};

mod adoption_context;
pub(crate) use adoption_context::ProfileAdoptionContext;
mod import;
#[cfg(test)]
#[path = "profile_publication/import_tests.rs"]
mod import_tests;
mod merge;
mod pending;
mod receipt;
mod source;
use source::Source;

type PendingDispatch = ([u8; 16], Vec<u8>);

/// Owner-bound local baseline and mutable request; prepare before any network await.
pub struct ProfilePublication {
    owner: String,
    baseline: Option<Profile>,
    hidden: bool,
    request: Profile,
    source: Source,
    directory_only: bool,
    pending_job: Option<[u8; 16]>,
}

impl ProfilePublication {
    // The actual local baseline stays unchanged for admission and concurrent directory edits.
    pub(crate) fn directory_from(&mut self, published: &Profile) {
        self.request = published.clone();
        self.source = Source::Present(Box::new(published.clone()));
        self.directory_only = true;
        if let Some(local) = &self.baseline {
            self.request.version = self.request.version.max(local.version);
            if local.pow_bits > self.request.pow_bits {
                (self.request.pow_nonce, self.request.pow_bits) = (local.pow_nonce, local.pow_bits);
            }
        }
    }

    pub(crate) fn directory_source(&self) -> Option<&Profile> {
        match (&self.source, self.directory_only) {
            (Source::Present(profile), true) => Some(profile.as_ref()),
            _ => None,
        }
    }

    // Without a proven editable merge base, adoption must ask rather than discard old edits.
    fn adoption_conflicts(&self, published: &Profile) -> bool {
        let Some(mut local) = self.baseline.clone() else {
            return false;
        };
        local.version = published.version;
        local.deleted = published.deleted;
        local.previous.clone_from(&published.previous);
        local.search_only = published.search_only;
        local.pow_nonce = published.pow_nonce;
        local.pow_bits = published.pow_bits;
        local.devices.clone_from(&published.devices);
        local.device_owners.clone_from(&published.device_owners);
        local != *published
    }

    fn reconcile(&self, current: Option<Profile>, published: &Profile) -> Profile {
        let initial = Profile::default();
        let baseline = self.baseline.as_ref().unwrap_or(&initial);
        current.map_or_else(
            || published.clone(),
            |current| {
                if self.directory_only {
                    merge::directory_completion(baseline, &current, published)
                } else {
                    merge::merge(baseline, &current, published)
                }
            },
        )
    }

    /// The request to validate, enrich with this device, then publish.
    #[must_use]
    pub fn draft(&self) -> &Profile {
        &self.request
    }

    /// Modify the request before passing the immutable prepared attempt to publication.
    pub fn draft_mut(&mut self) -> &mut Profile {
        &mut self.request
    }

    /// Whether a device-only relist should keep this prepared profile hidden.
    #[must_use]
    pub fn hidden(&self) -> bool {
        self.hidden
    }
}

/// Exact accepted output and the separately committed local draft.
#[derive(Debug)]
pub struct ProfilePublicationOutcome {
    /// The exact ordinary profile verified at the node, never overlaid with pending edits.
    pub published: Profile,
    /// Current local fields, including edits not present in published output.
    pub draft: Profile,
    /// Whether the local profile remains hidden from search.
    pub hidden: bool,
    /// Local content differs from the accepted profile, excluding a hidden-version increment.
    pub pending: bool,
}

impl ProfilePublicationOutcome {
    fn snapshot(published: &Profile, draft: Profile, hidden: bool) -> Self {
        let mut content = draft.clone();
        content.version = published.version;
        content.previous.clone_from(&published.previous);
        content.search_only = published.search_only;
        Self {
            published: published.clone(),
            pending: content != *published,
            draft,
            hidden,
        }
    }
}

fn same_review(reviewed: &Profile, request: &Profile) -> bool {
    let mut reviewed = reviewed.clone();
    reviewed.pow_nonce = request.pow_nonce;
    reviewed.pow_bits = request.pow_bits;
    reviewed == *request
}

impl Store {
    /// Opaque owner-bound revision of the draft and visibility, independent of proof progress.
    #[must_use]
    pub fn profile_review_revision(&self, draft: &Profile, hidden: bool) -> [u8; 32] {
        let mut reviewed = draft.clone();
        reviewed.pow_nonce = 0;
        reviewed.pow_bits = 0;
        let mut encoded = self.owner_peer_id.as_bytes().to_vec();
        encoded.extend([0, u8::from(hidden)]);
        encoded.extend(reviewed.encode_to_vec());
        sha256(&encoded)
    }

    // Ordinary observation/listing clocks only; editable and hidden search versions are separate.
    pub(crate) fn ordinary_profile_floor(&self) -> Result<u64, Error> {
        Ok(self.own_profile_seen()?.max(self.device_listed()?))
    }

    /// Read current draft/visibility after follow-up network awaits, retaining exact readback.
    ///
    /// # Errors
    /// Returns owner mismatch, missing/invalid persisted draft or database errors.
    pub fn profile_publication_state(
        &self,
        identity: &Identity,
        published: &Profile,
    ) -> Result<ProfilePublicationOutcome, Error> {
        let snapshot = self.prepare_profile_publication(identity)?;
        let hidden = snapshot.hidden;
        let draft = snapshot
            .baseline
            .ok_or(Error::ProfileCompletionSuperseded)?;
        Ok(ProfilePublicationOutcome::snapshot(
            published, draft, hidden,
        ))
    }

    /// Read draft and visibility from one snapshot, before publication or device enrichment.
    ///
    /// # Errors
    /// Returns owner mismatch, invalid persisted state or database errors.
    pub fn prepare_profile_publication(
        &self,
        identity: &Identity,
    ) -> Result<ProfilePublication, Error> {
        if identity.peer_id() != self.owner_peer_id {
            return Err(Error::WrongIdentity);
        }
        let snapshot = Transaction::new_unchecked(&self.db, TransactionBehavior::Deferred)?;
        let prepared = self.profile_publication_snapshot()?;
        snapshot.commit()?;
        Ok(prepared)
    }

    /// Confirm the displayed review before proof begins, or reuse its existing pending job.
    ///
    /// Proof and cursor progress can advance between display and confirmation. Any other change
    /// rejects the review. An unresolved dispatch keeps ownership until reconciled.
    ///
    /// # Errors
    /// Returns wrong identity, randomness or storage errors. Returns `None` if superseded.
    pub fn confirm_profile_publication_review(
        &self,
        review: &ProfilePublication,
    ) -> Result<Option<[u8; 16]>, Error> {
        if review.owner != self.owner_peer_id {
            return Err(Error::WrongIdentity);
        }
        let transaction = Transaction::new_unchecked(&self.db, TransactionBehavior::Immediate)?;
        let current = self.profile_publication_snapshot()?;
        if review.hidden != current.hidden || !same_review(&review.request, &current.request) {
            return Ok(None);
        }
        match self.pending_profile_publication()? {
            Some((id, request, hidden))
                if hidden == current.hidden && same_review(&request, &current.request) =>
            {
                return Ok(Some(id));
            }
            Some((id, _, _)) if !self.cancel_pending_profile_publication(id)? => return Ok(None),
            _ => {}
        }
        let mut id = [0; 16];
        getrandom::fill(&mut id).map_err(|_| Error::Random)?;
        let inserted =
            self.save_pending_profile_publication(id, &current.request, current.hidden)?;
        transaction.commit()?;
        Ok(inserted.then_some(id))
    }

    /// Allocate an ID and persist the exact reviewed snapshot if it is still current.
    ///
    /// # Errors
    /// Returns an owner mismatch, randomness failure, or storage failure.
    pub fn record_reviewed_profile_publication(
        &self,
        attempt: &ProfilePublication,
    ) -> Result<Option<[u8; 16]>, Error> {
        let mut id = [0; 16];
        getrandom::fill(&mut id).map_err(|_| Error::Random)?;
        Ok(self
            .save_reviewed_profile_publication(id, attempt)?
            .then_some(id))
    }

    /// Persist the exact reviewed snapshot carried by a prepared publication.
    ///
    /// # Errors
    /// Returns an owner mismatch or a storage failure.
    pub fn save_reviewed_profile_publication(
        &self,
        id: [u8; 16],
        attempt: &ProfilePublication,
    ) -> Result<bool, Error> {
        if attempt.owner != self.owner_peer_id {
            return Err(Error::WrongIdentity);
        }
        let transaction = Transaction::new_unchecked(&self.db, TransactionBehavior::Immediate)?;
        let current = self.profile_publication_snapshot()?;
        let saved = current.request == attempt.request
            && current.hidden == attempt.hidden
            && self.save_pending_profile_publication(id, &attempt.request, attempt.hidden)?;
        transaction.commit()?;
        Ok(saved)
    }

    /// Prepare a saved publication for dispatch or for reconciliation of an existing dispatch.
    ///
    /// Proof progress may change while the reviewed public fields stay the same.
    ///
    /// # Errors
    /// Returns owner mismatch, invalid persisted state or database errors.
    pub fn prepare_pending_profile_publication(
        &self,
        identity: &Identity,
        job_id: [u8; 16],
    ) -> Result<Option<ProfilePublication>, Error> {
        self.prepare_pending_publication(identity, job_id, true)
    }

    pub(super) fn prepare_pending_publication(
        &self,
        identity: &Identity,
        job_id: [u8; 16],
        reconcile_dispatched: bool,
    ) -> Result<Option<ProfilePublication>, Error> {
        if identity.peer_id() != self.owner_peer_id {
            return Err(Error::WrongIdentity);
        }
        let snapshot = Transaction::new_unchecked(&self.db, TransactionBehavior::Deferred)?;
        let Some((id, reviewed, hidden)) = self.pending_profile_publication()? else {
            return Ok(None);
        };
        let mut prepared = self.profile_publication_snapshot()?;
        prepared.pending_job = Some(job_id);
        let review_matches = hidden == prepared.hidden && same_review(&reviewed, &prepared.request);
        let dispatched = reconcile_dispatched && self.profile_publication_dispatch(id)?.is_some();
        if dispatched && !review_matches {
            prepared.request = reviewed;
        }
        snapshot.commit()?;
        Ok((id == job_id && (review_matches || dispatched)).then_some(prepared))
    }

    /// Reconcile an exact, verified node readback after a restart.
    ///
    /// # Errors
    /// Returns storage, owner or supersession errors.
    pub fn reconcile_pending_publication(
        &self,
        identity: &Identity,
        job_id: [u8; 16],
        published: &Profile,
    ) -> Result<ProfilePublicationOutcome, Error> {
        let (id, reviewed, hidden) = self
            .pending_profile_publication()?
            .ok_or(Error::ProfileCompletionSuperseded)?;
        if id != job_id {
            return Err(Error::ProfileCompletionSuperseded);
        }
        let mut request = published.clone();
        request.version = request
            .version
            .checked_sub(1)
            .ok_or(Error::InvalidSetting)?;
        let attempt = ProfilePublication {
            owner: self.owner_peer_id.clone(),
            baseline: Some(reviewed),
            hidden,
            request,
            source: Source::Unchecked,
            directory_only: false,
            pending_job: Some(job_id),
        };
        self.commit_profile_publication(identity, &attempt, published, false)
    }

    // Caller holds a read snapshot or the completion writer; never begin a nested transaction.
    fn profile_publication_snapshot(&self) -> Result<ProfilePublication, Error> {
        let baseline = self.profile_draft()?;
        Ok(ProfilePublication {
            owner: self.owner_peer_id.clone(),
            request: baseline.clone().unwrap_or_default(),
            baseline,
            source: Source::Unchecked,
            directory_only: false,
            pending_job: None,
            hidden: self.profile_hidden()?,
        })
    }

    /// Atomically project an exact own readback while retaining post-prepare local edits.
    ///
    /// The caller verifies signed readback first. Network and proof search stay outside this
    /// transaction. A remote success can precede a refused/failed local completion.
    ///
    /// # Errors
    /// Returns owner/readback mismatch, exhaustion, supersession, search fork or storage errors.
    /// Draft, queue, visibility and blob pruning roll back together.
    pub fn commit_profile_publication(
        &self,
        identity: &Identity,
        attempt: &ProfilePublication,
        published: &Profile,
        stay_hidden: bool,
    ) -> Result<ProfilePublicationOutcome, Error> {
        let mut expected = self.profile_publication_record(identity, attempt)?;
        // The network fence is protected metadata bound after the editor request was captured.
        expected.previous.clone_from(&published.previous);
        if expected != *published {
            return Err(Error::InvalidSetting);
        }
        let signed = published.sign(identity);
        let hashes: Vec<_> = published
            .photos
            .iter()
            .flat_map(|photo| photo.full.iter().chain([&photo.thumbnail]).cloned())
            .collect();
        let transaction = Transaction::new_unchecked(&self.db, TransactionBehavior::Immediate)?;
        if let Some(job_id) = attempt.pending_job {
            pending::verify_dispatched_record(self, job_id, &signed)?;
        }
        let current = self.profile_draft()?;
        let known = self.search_profile_known(&signed)?;
        self.admit_publication(attempt, current.as_ref(), published.version, known)?;
        let mut draft = attempt.reconcile(current, published);
        let queued = if stay_hidden {
            draft.version = draft
                .version
                .checked_add(1)
                .ok_or(Error::ProfileVersionExhausted)?;
            Profile::search_tombstone(draft.version, draft.pow_nonce, draft.pow_bits)
        } else {
            published.clone()
        };
        self.save_profile_draft(&draft)?;
        self.hold_search_profile_in_tx(&queued.sign(identity))?;
        self.set_profile_hidden(stay_hidden)?;
        profile_retention::retain(&transaction, &hashes, &draft)?;
        self.remember_profile_completion(identity, published, &queued)?;
        if let Some(job_id) = attempt.pending_job {
            self.retire_pending_profile_publication(job_id)?;
        }
        transaction.commit()?;
        Ok(ProfilePublicationOutcome::snapshot(
            published,
            draft,
            stay_hidden,
        ))
    }

    /// Recheck that a prepared job still belongs to the confirmed draft before dispatch.
    pub(crate) fn check_pending_publication(
        &self,
        identity: &Identity,
        attempt: &ProfilePublication,
    ) -> Result<(), Error> {
        let Some(id) = attempt.pending_job else {
            return Ok(());
        };
        self.prepare_pending_publication(identity, id, false)?
            .map(|_| ())
            .ok_or(Error::ProfileCompletionSuperseded)
    }

    pub(crate) fn pending_dispatch(
        &self,
        attempt: &ProfilePublication,
    ) -> Result<Option<PendingDispatch>, Error> {
        let Some(id) = attempt.pending_job else {
            return Ok(None);
        };
        Ok(self
            .profile_publication_dispatch(id)?
            .map(|signed| (id, signed)))
    }

    pub(crate) fn record_pending_dispatch(
        &self,
        attempt: &ProfilePublication,
        signed: &[u8],
    ) -> Result<(), Error> {
        let Some(id) = attempt.pending_job else {
            return Ok(());
        };
        let transaction = Transaction::new_unchecked(&self.db, TransactionBehavior::Immediate)?;
        let current = self.profile_publication_snapshot()?;
        if current.baseline != attempt.baseline || current.hidden != attempt.hidden {
            return Err(Error::ProfileCompletionSuperseded);
        }
        if !self.record_profile_publication_dispatch(id, signed)?
            && self.profile_publication_dispatch(id)?.as_deref() != Some(signed)
        {
            return Err(Error::ProfileCompletionSuperseded);
        }
        transaction.commit()?;
        Ok(())
    }

    /// Freeze and validate the exact next record before any network request.
    pub(crate) fn profile_publication_record(
        &self,
        identity: &Identity,
        attempt: &ProfilePublication,
    ) -> Result<Profile, Error> {
        if identity.peer_id() != self.owner_peer_id || attempt.owner != self.owner_peer_id {
            return Err(Error::WrongIdentity);
        }
        let mut expected = attempt.request.clone();
        expected.version = expected
            .version
            .checked_add(1)
            .ok_or(Error::ProfileVersionExhausted)?;
        if expected.deleted {
            return Err(Error::InvalidSetting);
        }
        Ok(expected)
    }

    // Caller owns the immediate writer, including both snapshot reads and the final projection.
    fn admit_publication(
        &self,
        attempt: &ProfilePublication,
        current: Option<&Profile>,
        version: u64,
        known: bool,
    ) -> Result<(), Error> {
        let missing = attempt.baseline.is_some() && current.is_none();
        let local_version = current.map_or(0, |draft| draft.version);
        let floor = local_version
            .max(self.own_profile_seen()?)
            .max(self.known_search_version()?);
        let changed_visibility = self.profile_hidden()? != attempt.hidden;
        if missing
            || floor > version
            || (!known && (local_version == version || changed_visibility))
        {
            return Err(Error::ProfileCompletionSuperseded);
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "profile_publication_tests.rs"]
mod tests;
