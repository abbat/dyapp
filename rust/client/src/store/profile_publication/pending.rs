//! Encoding of the reviewed profile and visibility before network dispatch.
use dyapp_profile::Profile;
use prost::Message;

use rusqlite::{params, OptionalExtension};

use super::{Error, Store};

const KEY: &str = "profile_publication_pending";
const DISPATCH_KEY: &str = "profile_publication_dispatch";

impl Store {
    /// Save the reviewed profile before dispatch. An existing job keeps ownership
    /// until it is reconciled or cancelled.
    ///
    /// # Errors
    /// Returns database errors.
    pub fn save_pending_profile_publication(
        &self,
        id: [u8; 16],
        profile: &Profile,
        hidden: bool,
    ) -> Result<bool, Error> {
        let inserted = self.db.execute(
            "INSERT INTO `settings` (`key`, `format_version`, `value`) VALUES (?1, 1, ?2)
             ON CONFLICT (`key`) DO NOTHING",
            params![KEY, encode(id, profile, hidden)],
        )?;
        Ok(inserted == 1)
    }

    // Retirement after verified completion runs under the publication writer.
    pub(super) fn retire_pending_profile_publication(&self, id: [u8; 16]) -> Result<bool, Error> {
        self.db.execute(
            "DELETE FROM `settings` WHERE `key` = ?1 AND substr(`value`, 1, 16) = ?2",
            params![DISPATCH_KEY, id.as_slice()],
        )?;
        self.cancel_pending_profile_publication(id)
    }

    /// Cancel only the matching job, even when two jobs review identical content.
    ///
    /// # Errors
    /// Returns database errors.
    pub fn cancel_pending_profile_publication(&self, id: [u8; 16]) -> Result<bool, Error> {
        let deleted = self.db.execute(
            "DELETE FROM `settings`
             WHERE `key` = ?1 AND `format_version` = 1 AND substr(`value`, 1, 16) = ?2
             AND NOT EXISTS (SELECT 1 FROM `settings` WHERE `key` = ?3)",
            params![KEY, id.as_slice(), DISPATCH_KEY],
        )?;
        Ok(deleted == 1)
    }

    /// Save the exact signed bytes before sending. A competing cancellation or
    /// dispatch can win, but cannot overwrite this record.
    ///
    /// # Errors
    /// Returns storage errors.
    pub fn record_profile_publication_dispatch(
        &self,
        id: [u8; 16],
        signed: &[u8],
    ) -> Result<bool, Error> {
        let mut bytes = id.to_vec();
        bytes.extend_from_slice(signed);
        let inserted = self.db.execute(
            "INSERT INTO `settings` (`key`, `format_version`, `value`)
             SELECT ?1, 1, ?2 FROM `settings`
             WHERE `key` = ?3 AND `format_version` = 1 AND substr(`value`, 1, 16) = ?4
             ON CONFLICT (`key`) DO NOTHING",
            params![DISPATCH_KEY, bytes, KEY, id.as_slice()],
        )?;
        Ok(inserted == 1)
    }

    /// Read the exact signed bytes recorded for this job before dispatch.
    ///
    /// # Errors
    /// Returns storage errors or rejects an unsupported record format.
    pub fn profile_publication_dispatch(&self, id: [u8; 16]) -> Result<Option<Vec<u8>>, Error> {
        let row: Option<(i64, Vec<u8>)> = self
            .db
            .query_row(
                "SELECT `format_version`, substr(`value`, 17) FROM `settings`
                 WHERE `key` = ?1 AND substr(`value`, 1, 16) = ?2",
                params![DISPATCH_KEY, id.as_slice()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        row.map(|(format, signed)| {
            if format != 1 || signed.is_empty() {
                return Err(Error::InvalidSetting);
            }
            Ok(signed)
        })
        .transpose()
    }

    /// Read the reviewed profile and visibility from the local identity database.
    ///
    /// # Errors
    /// Returns storage errors or rejects malformed or unsupported records.
    pub fn pending_profile_publication(&self) -> Result<Option<([u8; 16], Profile, bool)>, Error> {
        let row: Option<(i64, Vec<u8>)> = self
            .db
            .query_row(
                "SELECT `format_version`, `value` FROM `settings` WHERE `key` = ?1",
                [KEY],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        row.map(|(format, bytes)| {
            if format != 1 {
                return Err(Error::InvalidSetting);
            }
            decode(&bytes)
        })
        .transpose()
    }
}

pub(super) fn verify_dispatched_record(
    store: &Store,
    id: [u8; 16],
    record: &dyapp_identity::SignedRecord,
) -> Result<(), Error> {
    let encoded = record.encode_to_vec();
    if store.profile_publication_dispatch(id)?.as_deref() == Some(encoded.as_slice()) {
        return Ok(());
    }
    Err(Error::ProfileCompletionSuperseded)
}

fn encode(id: [u8; 16], profile: &Profile, hidden: bool) -> Vec<u8> {
    let mut bytes = id.to_vec();
    bytes.push(u8::from(hidden));
    bytes.extend(profile.encode_to_vec());
    bytes
}

fn decode(bytes: &[u8]) -> Result<([u8; 16], Profile, bool), Error> {
    let (id, bytes) = bytes
        .split_first_chunk::<16>()
        .ok_or(Error::InvalidSetting)?;
    let (hidden, body) = bytes.split_first().ok_or(Error::InvalidSetting)?;
    if *hidden > 1 {
        return Err(Error::InvalidSetting);
    }
    let profile = Profile::decode(body).map_err(|_| Error::InvalidSetting)?;
    Ok((*id, profile, *hidden != 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use dyapp_identity::Identity;

    #[test]
    fn changed_draft_cannot_be_saved_under_previous_consent() {
        let dir = dyapp_test_support::test_dir().unwrap();
        let identity = Identity::from_secret(&[7; 32]);
        let store = Store::open(&dir.path().join("client.db"), &identity).unwrap();
        let reviewed = store.prepare_profile_publication(&identity).unwrap();
        let edited = Profile {
            name: "Changed after confirmation".into(),
            ..Profile::default()
        };
        store.save_profile_draft(&edited).unwrap();

        assert!(!store
            .save_reviewed_profile_publication([1; 16], &reviewed)
            .unwrap());
        assert_eq!(store.pending_profile_publication().unwrap(), None);

        let confirmed = store.prepare_profile_publication(&identity).unwrap();
        assert!(store
            .save_reviewed_profile_publication([2; 16], &confirmed)
            .unwrap());
        assert_eq!(
            store.pending_profile_publication().unwrap(),
            Some(([2; 16], edited, false))
        );
    }

    #[test]
    fn completed_publication_retires_its_pending_job() {
        let dir = dyapp_test_support::test_dir().unwrap();
        let identity = Identity::from_secret(&[7; 32]);
        let store = Store::open(&dir.path().join("client.db"), &identity).unwrap();
        let reviewed = Profile::default();
        let id = [1; 16];
        store.save_profile_draft(&reviewed).unwrap();
        assert!(store
            .save_pending_profile_publication(id, &reviewed, false)
            .unwrap());
        let progressed = Profile {
            pow_nonce: 42,
            ..reviewed.clone()
        };
        store.save_profile_draft(&progressed).unwrap();
        check_cancelled_attempt(&store, &identity, id);
        let id = [2; 16];
        assert!(store
            .save_pending_profile_publication(id, &reviewed, false)
            .unwrap());
        let attempt = store
            .prepare_pending_profile_publication(&identity, id)
            .unwrap()
            .unwrap();
        let published = store
            .profile_publication_record(&identity, &attempt)
            .unwrap();
        assert_eq!(published.pow_nonce, progressed.pow_nonce);
        let signed = published.sign(&identity).encode_to_vec();
        check_initial_dispatch(&store, &identity, &attempt, &published, id, &signed);
        drop(store);
        let store = Store::open(&dir.path().join("client.db"), &identity).unwrap();
        check_reopened_dispatch(&store, &attempt, id, &signed);
        let changed = Profile {
            name: "Edited during dispatch".into(),
            ..progressed.clone()
        };
        check_dispatch_conflicts(
            &store,
            &identity,
            &attempt,
            &signed,
            &changed,
            &progressed,
            &published,
        );
        assert_eq!(
            store.pending_profile_publication().unwrap(),
            Some((id, reviewed, false))
        );
        check_reconciliation(&store, &identity, &attempt, id, &published, &changed);
    }

    fn check_reconciliation(
        store: &Store,
        identity: &Identity,
        attempt: &super::super::ProfilePublication,
        id: [u8; 16],
        published: &Profile,
        changed: &Profile,
    ) {
        store.save_profile_draft(changed).unwrap();
        let recovery = store
            .prepare_pending_profile_publication(identity, id)
            .unwrap()
            .unwrap();
        assert_ne!(recovery.draft().name, changed.name);
        assert!(matches!(
            store.check_pending_publication(identity, &recovery),
            Err(Error::ProfileCompletionSuperseded)
        ));
        store
            .reconcile_pending_publication(identity, id, published)
            .unwrap();
        assert_eq!(store.profile_draft().unwrap().unwrap().name, changed.name);
        assert_eq!(store.pending_profile_publication().unwrap(), None);
        assert_eq!(store.profile_publication_dispatch(id).unwrap(), None);
        assert!(matches!(
            store.check_pending_publication(identity, attempt),
            Err(Error::ProfileCompletionSuperseded)
        ));
    }

    fn check_initial_dispatch(
        store: &Store,
        identity: &Identity,
        attempt: &super::super::ProfilePublication,
        published: &Profile,
        id: [u8; 16],
        signed: &[u8],
    ) {
        assert!(matches!(
            store.commit_profile_publication(identity, attempt, published, false),
            Err(Error::ProfileCompletionSuperseded)
        ));
        store.record_pending_dispatch(attempt, signed).unwrap();
        assert_eq!(
            store.profile_publication_dispatch(id).unwrap().as_deref(),
            Some(signed)
        );
        assert_eq!(store.profile_publication_dispatch([3; 16]).unwrap(), None);
    }

    fn check_cancelled_attempt(store: &Store, identity: &Identity, id: [u8; 16]) {
        let attempt = store
            .prepare_pending_profile_publication(identity, id)
            .unwrap()
            .unwrap();
        assert!(store.cancel_pending_profile_publication(id).unwrap());
        assert!(matches!(
            store.check_pending_publication(identity, &attempt),
            Err(Error::ProfileCompletionSuperseded)
        ));
    }

    fn check_reopened_dispatch(
        store: &Store,
        attempt: &super::super::ProfilePublication,
        id: [u8; 16],
        signed: &[u8],
    ) {
        assert_eq!(
            store.profile_publication_dispatch(id).unwrap().as_deref(),
            Some(signed)
        );
        assert_eq!(
            store.pending_dispatch(attempt).unwrap(),
            Some((id, signed.to_vec()))
        );
        assert!(!store.cancel_pending_profile_publication(id).unwrap());
        assert!(!store
            .record_profile_publication_dispatch(id, signed)
            .unwrap());
    }

    fn check_dispatch_conflicts(
        store: &Store,
        identity: &Identity,
        attempt: &super::super::ProfilePublication,
        signed: &[u8],
        changed: &Profile,
        progressed: &Profile,
        published: &Profile,
    ) {
        store.save_profile_draft(changed).unwrap();
        assert!(matches!(
            store.record_pending_dispatch(attempt, signed),
            Err(Error::ProfileCompletionSuperseded)
        ));
        store.save_profile_draft(progressed).unwrap();
        store.record_pending_dispatch(attempt, signed).unwrap();
        assert!(matches!(
            store.record_pending_dispatch(attempt, b"different"),
            Err(Error::ProfileCompletionSuperseded)
        ));
        let mut wrong_condition = published.clone();
        wrong_condition.previous = Some(dyapp_profile::ProfileCondition::observed(None).unwrap());
        assert!(matches!(
            store.commit_profile_publication(identity, attempt, &wrong_condition, false),
            Err(Error::ProfileCompletionSuperseded)
        ));
        let mut invalid = published.clone();
        invalid.name = "Unconfirmed".into();
        assert!(store
            .commit_profile_publication(identity, attempt, &invalid, false)
            .is_err());
    }
}
