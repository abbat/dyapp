//! Local block, mute and favorite flags, contact names, passes and verified marks per peer. Never
//! published; only the owner's other devices hear of them, and the newest change wins there.

use super::likes::{load_hlc, save_hlc};
use super::{collect_bounded, Error, Store, MAX_RESULT_ROWS};
use crate::chat::PeerChange;
use crate::PreparedEnvelope;
use dyapp_messaging::hlc::{HybridClock, Timestamp};
use dyapp_profile::{is_clean_text, VerifiedProfile, MAX_FIELD_CHARS};

pub(super) mod verification;
#[cfg(test)]
mod verification_tests;
use rusqlite::types::Value;
use rusqlite::{params, Connection, OptionalExtension};

mod flags;
use flags::PeerFlag;

// `seen_devices`: the device keys of the newest profile seen or verified, 32 bytes each; NULL
// before the first. `seen_version` is the legacy clamp; `seen_version_exact` is its eight-byte
// unsigned big-endian authority. A missing marker at the clamp is ambiguous. `verified`: the safety number or QR
// code was compared for those keys. `new_device`: a profile added a device, until acknowledged.
// Each *_hlc column keeps the newest private field change shared with own devices.
pub(super) const SCHEMA: &str = r"
CREATE TABLE `peers` (
    `peer_id` TEXT PRIMARY KEY NOT NULL,
    `blocked` INTEGER NOT NULL DEFAULT 0 CHECK (`blocked` IN (0, 1)),
    `muted` INTEGER NOT NULL DEFAULT 0 CHECK (`muted` IN (0, 1)),
    `local_name` TEXT NOT NULL DEFAULT '',
    `seen_devices` BLOB,
    `seen_version` INTEGER,
    `seen_version_exact` BLOB CHECK (`seen_version_exact` IS NULL OR length(`seen_version_exact`) = 8),
    `verified` INTEGER NOT NULL DEFAULT 0 CHECK (`verified` IN (0, 1)),
    `new_device` INTEGER NOT NULL DEFAULT 0 CHECK (`new_device` IN (0, 1)),
    `blocked_hlc` INTEGER NOT NULL DEFAULT 0,
    `muted_hlc` INTEGER NOT NULL DEFAULT 0,
    `name_hlc` INTEGER NOT NULL DEFAULT 0,
    `favorite` INTEGER NOT NULL DEFAULT 0 CHECK (`favorite` IN (0, 1)),
    `favorite_hlc` INTEGER NOT NULL DEFAULT 0,
    `blocked_device` BLOB NOT NULL DEFAULT x'',
    `muted_device` BLOB NOT NULL DEFAULT x'',
    `name_device` BLOB NOT NULL DEFAULT x'',
    `favorite_device` BLOB NOT NULL DEFAULT x'',
    `note` TEXT NOT NULL DEFAULT '',
    `note_hlc` INTEGER NOT NULL DEFAULT 0,
    `note_device` BLOB NOT NULL DEFAULT x''
) STRICT;
";

/// The name an app shows for a peer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContactName {
    /// The name this profile gave the peer; it replaces the public name everywhere.
    Local(String),
    /// The peer's own public name, shown with the verified or unverified mark.
    Public {
        /// The profile's `name` field.
        name: String,
        /// Whether the safety number or QR code was compared and no device was added since.
        verified: bool,
    },
    /// Neither a local nor a public name.
    Unnamed,
}

/// The local/public name and first cached profile thumbnail presented for a contact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactView {
    /// Empty when neither a local nor a public name is known.
    pub name: String,
    /// Public-name verification only; absent for local and unnamed contacts.
    pub verified: Option<bool>,
    /// First cached thumbnail hash, or empty without a cached photo.
    pub photo: Vec<u8>,
}

/// Merge by HLC, authenticated device key, then value for conflicting clock reuse.
fn apply_change(
    db: &Connection,
    peer_id: &str,
    change: &PeerChange,
    at: Timestamp,
    source_device: &[u8],
) -> Result<bool, Error> {
    let (column, stamp, actor, value) = match change {
        PeerChange::Blocked(on) => ("blocked", "blocked_hlc", "blocked_device", Value::from(*on)),
        PeerChange::Muted(on) => ("muted", "muted_hlc", "muted_device", Value::from(*on)),
        PeerChange::Favorite(on) => (
            "favorite",
            "favorite_hlc",
            "favorite_device",
            Value::from(*on),
        ),
        PeerChange::Name(name) => (
            "local_name",
            "name_hlc",
            "name_device",
            Value::from(name.clone()),
        ),
        PeerChange::Note(note) => {
            if !crate::chat::valid_note(note) {
                return Err(Error::InvalidSetting);
            }
            ("note", "note_hlc", "note_device", Value::from(note.clone()))
        }
        PeerChange::Passed(on) => return write_pass(db, peer_id, *on, at, source_device),
    };
    let at = i64::try_from(u64::from(at)).map_err(|_| Error::ClockRange)?;
    // sql-format: column identifiers are the literals above, never caller input.
    let changed = db.execute(
        &format!(
            "INSERT INTO `peers` (`peer_id`, `{column}`, `{stamp}`, `{actor}`) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (`peer_id`) DO UPDATE SET `{column}` = `excluded`.`{column}`,
             `{stamp}` = `excluded`.`{stamp}`, `{actor}` = `excluded`.`{actor}`
             WHERE (`excluded`.`{stamp}`, `excluded`.`{actor}`, `excluded`.`{column}`)
                 > (`peers`.`{stamp}`, `peers`.`{actor}`, `peers`.`{column}`)"
        ),
        params![peer_id, value, at, source_device],
    )?;
    Ok(changed != 0)
}

fn write_pass(
    db: &Connection,
    peer_id: &str,
    passed: bool,
    at: Timestamp,
    source_device: &[u8],
) -> Result<bool, Error> {
    let at = i64::try_from(u64::from(at)).map_err(|_| Error::ClockRange)?;
    let changed = db.execute(
        "INSERT INTO `pass_history` (`peer_id`, `passed`, `updated_hlc`, `updated_device`) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (`peer_id`) DO UPDATE SET `passed` = `excluded`.`passed`,
         `updated_hlc` = `excluded`.`updated_hlc`, `updated_device` = `excluded`.`updated_device`
         WHERE (`excluded`.`updated_hlc`, `excluded`.`updated_device`, `excluded`.`passed`)
             > (`pass_history`.`updated_hlc`, `pass_history`.`updated_device`, `pass_history`.`passed`)",
        params![peer_id, i64::from(passed), at, source_device],
    )?;
    Ok(changed != 0)
}

impl Store {
    /// Set or undo a local pass. An older event cannot overwrite a newer one.
    /// Returns whether the stored state changed.
    ///
    /// # Errors
    /// Returns database errors or [`Error::ClockRange`] if the timestamp cannot be stored.
    pub fn set_pass(&self, peer_id: &str, passed: bool, at: Timestamp) -> Result<bool, Error> {
        write_pass(&self.db, peer_id, passed, at, &[])
    }

    /// The next own clock value.
    ///
    /// # Errors
    /// Returns database errors or clock-range errors while loading or saving the clock.
    pub fn tick(&mut self, wall_ms: u64) -> Result<Timestamp, Error> {
        let at = HybridClock::resume(load_hlc(&self.db)?).now_at(wall_ms);
        let tx = self.db.transaction()?;
        save_hlc(&tx, at)?;
        tx.commit()?;
        Ok(at)
    }

    /// Apply `change`, made here at `at`, on a device with no own group to send it in.
    ///
    /// # Errors
    /// Returns database errors, [`Error::ClockRange`] for an unrepresentable timestamp,
    /// or [`Error::InvalidSetting`] for an invalid note.
    pub fn apply_peer_change(
        &self,
        peer_id: &str,
        change: &PeerChange,
        at: Timestamp,
        source_device: &[u8],
    ) -> Result<(), Error> {
        apply_change(&self.db, peer_id, change, at, source_device).map(drop)
    }

    /// Apply `change`, made here at `hlc`, in the commit that stages it for the own devices.
    ///
    /// # Errors
    /// Returns change-validation, clock-range, database or outbound-staging errors.
    /// The transaction commits the peer change and outbound state together.
    pub fn stage_peer_change(
        &mut self,
        peer_id: &str,
        change: &PeerChange,
        hlc: u64,
        sealed_device: &[u8],
        writes: &[PreparedEnvelope],
        source_device: &[u8],
    ) -> Result<(), Error> {
        let tx = self.db.transaction()?;
        apply_change(&tx, peer_id, change, Timestamp::from(hlc), source_device)?;
        Self::stage_outbound_tx(&tx, None, sealed_device, writes, true)?;
        tx.commit()?;
        Ok(())
    }

    /// Apply `change` from another own device and move the clock past it, unless a newer change
    /// is held. Returns whether it applied.
    ///
    /// # Errors
    /// Returns database, clock-range, future-clock-skew or change-validation errors.
    /// Rejected changes do not commit their clock advancement.
    pub fn receive_peer_change(
        &mut self,
        peer_id: &str,
        change: &PeerChange,
        hlc: u64,
        wall_ms: u64,
        source_device: &[u8],
    ) -> Result<bool, Error> {
        let at = Timestamp::from(hlc);
        let tx = self.db.transaction()?;
        let clock = HybridClock::resume(load_hlc(&tx)?);
        save_hlc(&tx, clock.observe_at(at, wall_ms)?)?;
        let changed = apply_change(&tx, peer_id, change, at, source_device)?;
        tx.commit()?;
        Ok(changed)
    }

    /// Block or unblock `peer_id` on this profile.
    ///
    /// # Errors
    /// Returns database errors if reading or updating the peer state fails.
    pub fn set_blocked(&self, peer_id: &str, blocked: bool) -> Result<(), Error> {
        self.set_flag(PeerFlag::Blocked, peer_id, blocked)
    }

    /// Mute or unmute `peer_id` on this profile.
    ///
    /// # Errors
    /// Returns database errors if reading or updating the peer state fails.
    pub fn set_muted(&self, peer_id: &str, muted: bool) -> Result<(), Error> {
        self.set_flag(PeerFlag::Muted, peer_id, muted)
    }

    /// Whether this profile blocks `peer_id`; absent means not blocked.
    ///
    /// # Errors
    /// Returns database errors if reading or updating the peer state fails.
    pub fn blocked(&self, peer_id: &str) -> Result<bool, Error> {
        self.flag(PeerFlag::Blocked, peer_id)
    }

    /// Whether this profile mutes `peer_id`; absent means not muted.
    ///
    /// # Errors
    /// Returns database errors if reading or updating the peer state fails.
    pub fn muted(&self, peer_id: &str) -> Result<bool, Error> {
        self.flag(PeerFlag::Muted, peer_id)
    }

    /// Whether this identity has saved a peer; blocking hides it without erasing this flag.
    ///
    /// # Errors
    /// Returns database errors if reading or updating the peer state fails.
    pub fn favorite(&self, peer_id: &str) -> Result<bool, Error> {
        self.flag(PeerFlag::Favorite, peer_id)
    }

    /// Saved peers visible to the app, excluding blocked peers in stable Peer ID order.
    ///
    /// # Errors
    /// Returns database errors if reading or updating the peer state fails.
    pub fn favorite_peers(&self) -> Result<Vec<String>, Error> {
        let mut query = self.db.prepare(
            "SELECT `peer_id` FROM `peers` WHERE `favorite` = 1 AND `blocked` = 0 ORDER BY `peer_id`",
        )?;
        let rows = query.query_map([], |row| row.get(0))?;
        collect_bounded(rows, MAX_RESULT_ROWS)
    }

    /// Private note of this identity about a peer; absent means empty.
    ///
    /// # Errors
    /// Returns database errors if reading or updating the peer state fails.
    pub fn contact_note(&self, peer_id: &str) -> Result<String, Error> {
        Ok(self
            .db
            .query_row(
                "SELECT `note` FROM `peers` WHERE `peer_id` = ?1",
                [peer_id],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or_default())
    }

    /// Name `peer_id` on this profile only; an empty name clears it.
    ///
    /// # Errors
    /// Returns [`Error::InvalidName`] for an oversized or unclean name, or database errors.
    pub fn set_local_name(&self, peer_id: &str, name: &str) -> Result<(), Error> {
        if name.chars().count() > MAX_FIELD_CHARS || !is_clean_text(name) {
            return Err(Error::InvalidName);
        }
        self.db.execute(
            "INSERT INTO `peers` (`peer_id`, `local_name`) VALUES (?1, ?2)
             ON CONFLICT (`peer_id`) DO UPDATE SET `local_name` = `excluded`.`local_name`",
            params![peer_id, name],
        )?;
        Ok(())
    }

    /// The name this profile gave `peer_id`; empty means none.
    ///
    /// # Errors
    /// Returns database errors if reading or updating the peer state fails.
    pub fn local_name(&self, peer_id: &str) -> Result<String, Error> {
        let name = self
            .db
            .query_row(
                "SELECT `local_name` FROM `peers` WHERE `peer_id` = ?1",
                [peer_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(name.unwrap_or_default())
    }

    /// The name to show for the owner of `profile`: the local name, else its public name.
    ///
    /// # Errors
    /// Returns database errors if reading or updating the peer state fails.
    pub fn contact_name(&self, profile: &VerifiedProfile) -> Result<ContactName, Error> {
        let local = self.local_name(&profile.peer_id)?;
        Ok(if !local.is_empty() {
            ContactName::Local(local)
        } else if !profile.profile.name.is_empty() {
            ContactName::Public {
                name: profile.profile.name.clone(),
                verified: self.verified(profile)?,
            }
        } else {
            ContactName::Unnamed
        })
    }

    /// Project one peer using its corresponding cached profile, or only the local fallback.
    /// A local name hides the public mark but retains the cached photo.
    ///
    /// # Errors
    /// Returns the existing local-name and verified-contact storage errors.
    pub fn contact_view(
        &self,
        peer_id: &str,
        profile: Option<&VerifiedProfile>,
    ) -> Result<ContactView, Error> {
        let photo = profile
            .and_then(|profile| profile.profile.photos.first())
            .map_or_else(Vec::new, |photo| photo.thumbnail.clone());
        let name = match profile {
            Some(profile) => self.contact_name(profile)?,
            None => ContactName::Local(self.local_name(peer_id)?),
        };
        let (name, verified) = match name {
            ContactName::Local(name) => (name, None),
            ContactName::Public { name, verified } => (name, Some(verified)),
            ContactName::Unnamed => (String::new(), None),
        };
        Ok(ContactView {
            name,
            verified,
            photo,
        })
    }

    /// Take the verified mark off `peer_id`. The devices seen stay, so the notice still works.
    ///
    /// # Errors
    /// Returns database errors if reading or updating the peer state fails.
    pub fn clear_verified(&self, peer_id: &str) -> Result<(), Error> {
        self.db.execute(
            "UPDATE `peers` SET `verified` = 0 WHERE `peer_id` = ?1",
            [peer_id],
        )?;
        Ok(())
    }

    /// Whether the chat with `peer_id` shows the new-device notice.
    ///
    /// # Errors
    /// Returns database errors if reading or updating the peer state fails.
    pub fn new_device(&self, peer_id: &str) -> Result<bool, Error> {
        self.flag(PeerFlag::NewDevice, peer_id)
    }

    /// End the new-device notice for `peer_id` after the user acknowledged it.
    ///
    /// # Errors
    /// Returns database errors if reading or updating the peer state fails.
    pub fn acknowledge_new_device(&self, peer_id: &str) -> Result<(), Error> {
        self.set_flag(PeerFlag::NewDevice, peer_id, false)
    }

    /// Every peer this profile blocks, in Peer ID order.
    ///
    /// # Errors
    /// Returns database errors if reading or updating the peer state fails.
    pub fn blocked_peers(&self) -> Result<Vec<String>, Error> {
        let mut query = self
            .db
            .prepare("SELECT `peer_id` FROM `peers` WHERE `blocked` = 1 ORDER BY `peer_id`")?;
        let rows = query.query_map([], |row| row.get(0))?;
        collect_bounded(rows, MAX_RESULT_ROWS)
    }

    fn set_flag(&self, flag: PeerFlag, peer_id: &str, value: bool) -> Result<(), Error> {
        let column = flag.column();
        // sql-format: PeerFlag maps to fixed column literals.
        self.db.execute(
            &format!(
                "INSERT INTO `peers` (`peer_id`, `{column}`) VALUES (?1, ?2)
                 ON CONFLICT (`peer_id`) DO UPDATE SET `{column}` = `excluded`.`{column}`"
            ),
            params![peer_id, value],
        )?;
        Ok(())
    }

    fn flag(&self, flag: PeerFlag, peer_id: &str) -> Result<bool, Error> {
        let column = flag.column();
        let value = self
            .db
            // sql-format: PeerFlag maps to fixed column literals.
            .query_row(
                &format!("SELECT `{column}` FROM `peers` WHERE `peer_id` = ?1"),
                [peer_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(value.unwrap_or(false))
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Error, Store};
    use super::ContactName;
    use crate::chat::PeerChange;
    use crate::prepare_put;
    use dyapp_identity::{key_hash, Identity};
    use dyapp_messaging::hlc::Timestamp;
    use dyapp_messaging::mls::Device;
    use dyapp_profile::{Profile, VerifiedProfile};

    fn state(store: &Store) -> (bool, bool, bool, String, Vec<String>, String) {
        (
            store.blocked("bob").unwrap(),
            store.muted("bob").unwrap(),
            store.favorite("bob").unwrap(),
            store.local_name("bob").unwrap(),
            store.passed_peers().unwrap(),
            store.contact_note("bob").unwrap(),
        )
    }

    fn linked_copy(store: &Store, owner: &Identity) -> (dyapp_test_support::TestDir, Store) {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let mut copy = Store::open(&test_dir.path().join("copy.db"), owner).unwrap();
        copy.import_link_state(&store.link_state().unwrap())
            .unwrap();
        (test_dir, copy)
    }

    fn conflicting_timestamp(left: &mut Store, right: &mut Store) {
        let next = u64::from(Timestamp::new(2_000, 0));
        for flag in [false, true] {
            left.receive_peer_change("bob", &PeerChange::Favorite(flag), next, 2_000, &[3; 32])
                .unwrap();
        }
        for flag in [true, false] {
            right
                .receive_peer_change("bob", &PeerChange::Favorite(flag), next, 2_000, &[3; 32])
                .unwrap();
        }
        assert!(left.favorite("bob").unwrap() && right.favorite("bob").unwrap());
    }

    #[test]
    fn equal_clock_changes_converge_by_device_and_survive_linking() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let owner = Identity::try_generate().unwrap();
        let mut left = Store::open(&test_dir.path().join("client-1.db"), &owner).unwrap();
        let mut right = Store::open(&test_dir.path().join("client-2.db"), &owner).unwrap();
        let at = u64::from(Timestamp::new(1_000, 0));
        for (a, b) in [
            (PeerChange::Blocked(true), PeerChange::Blocked(false)),
            (PeerChange::Muted(true), PeerChange::Muted(false)),
            (PeerChange::Favorite(true), PeerChange::Favorite(false)),
            (PeerChange::Passed(true), PeerChange::Passed(false)),
            (
                PeerChange::Note("Private".into()),
                PeerChange::Note(String::new()),
            ),
            (
                PeerChange::Name("zulu".into()),
                PeerChange::Name("alpha".into()),
            ),
        ] {
            left.receive_peer_change("bob", &a, at, 1_000, &[1; 32])
                .unwrap();
            left.receive_peer_change("bob", &b, at, 1_000, &[2; 32])
                .unwrap();
            right
                .receive_peer_change("bob", &b, at, 1_000, &[2; 32])
                .unwrap();
            assert!(!right
                .receive_peer_change("bob", &a, at, 1_000, &[1; 32])
                .unwrap());
            assert_eq!(state(&left), state(&right));
            assert!(!left
                .receive_peer_change("bob", &b, at, 1_000, &[2; 32])
                .unwrap());
            let (_copy_test_dir, mut copy) = linked_copy(&left, &owner);
            assert!(!copy
                .receive_peer_change("bob", &a, at, 1_000, &[1; 32])
                .unwrap());
            assert_eq!(state(&copy), state(&left));
        }
        // A device reusing a timestamp with conflicting values also has a stable fallback.
        conflicting_timestamp(&mut left, &mut right);
    }

    fn assert_newest_own_device_changes(store: &mut Store, wall: u64) {
        let at = |ms| u64::from(Timestamp::new(ms, 0));
        for (new, old) in [
            (PeerChange::Blocked(true), PeerChange::Blocked(false)),
            (PeerChange::Muted(true), PeerChange::Muted(false)),
            (PeerChange::Passed(true), PeerChange::Passed(false)),
            (PeerChange::Favorite(true), PeerChange::Favorite(false)),
            (
                PeerChange::Name("New".to_owned()),
                PeerChange::Name("Old".to_owned()),
            ),
        ] {
            assert!(store
                .receive_peer_change("bob", &new, at(2_000), wall, &[2; 32])
                .unwrap());
            for stamp in [at(1_000), at(2_000)] {
                assert!(!store
                    .receive_peer_change("bob", &old, stamp, wall, &[1; 32])
                    .unwrap());
            }
        }
        assert!(store.blocked("bob").unwrap());
        assert!(store.muted("bob").unwrap());
        assert_eq!(store.passed_peers().unwrap(), ["bob"]);
        assert!(store.favorite("bob").unwrap());
        assert_eq!(store.local_name("bob").unwrap(), "New");
    }

    #[test]
    fn the_newest_change_from_any_own_device_wins() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let at = |ms| u64::from(Timestamp::new(ms, 0));
        let wall = 1_000_000;
        let alice = Identity::try_generate().unwrap();
        let mut store = Store::open(&test_dir.path().join("client-1.db"), &alice).unwrap();
        assert_newest_own_device_changes(&mut store, wall);

        let unblock = PeerChange::Blocked(false);
        assert!(store
            .receive_peer_change("bob", &unblock, at(3_000), wall, &[])
            .unwrap());
        assert!(!store.blocked("bob").unwrap());
        assert!(matches!(
            store.receive_peer_change("bob", &PeerChange::Blocked(true), at(wall * 10), wall, &[]),
            Err(Error::ClockSkew(_))
        ));
        assert!(!store.blocked("bob").unwrap());
        assert!(u64::from(store.tick(0).unwrap()) > at(3_000));

        // A linked device keeps the stamps, so a change older than the copy stays refused.
        let mut linked = Store::open(&test_dir.path().join("client-2.db"), &alice).unwrap();
        linked
            .import_link_state(&store.link_state().unwrap())
            .unwrap();
        let block = PeerChange::Blocked(true);
        assert!(!linked
            .receive_peer_change("bob", &block, at(2_500), wall, &[])
            .unwrap());
        assert!(!linked.blocked("bob").unwrap());
        assert!(linked.favorite("bob").unwrap());
        assert!(!linked
            .receive_peer_change("bob", &PeerChange::Favorite(false), at(1_500), wall, &[])
            .unwrap());
        assert!(linked.favorite("bob").unwrap());
        assert!(linked
            .receive_peer_change("bob", &PeerChange::Favorite(false), at(3_500), wall, &[])
            .unwrap());
        assert!(!linked.favorite("bob").unwrap());
    }

    #[test]
    fn favorites_survive_reopen_hide_blocks_and_stay_identity_local() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let owner = Identity::try_generate().unwrap();
        let path = test_dir.path().join("client-1.db");
        let store = Store::open(&path, &owner).unwrap();
        assert!(!store.favorite("bob").unwrap());
        store
            .apply_peer_change(
                "bob",
                &PeerChange::Favorite(true),
                Timestamp::new(1_000, 0),
                &[],
            )
            .unwrap();
        store
            .apply_peer_change(
                "carol",
                &PeerChange::Favorite(true),
                Timestamp::new(1_001, 0),
                &[],
            )
            .unwrap();
        store.set_blocked("bob", true).unwrap();
        assert_eq!(store.favorite_peers().unwrap(), ["carol"]);
        drop(store);
        let store = Store::open(&path, &owner).unwrap();
        assert!(store.favorite("bob").unwrap());
        store.set_blocked("bob", false).unwrap();
        assert_eq!(store.favorite_peers().unwrap(), ["bob", "carol"]);
        store
            .apply_peer_change(
                "bob",
                &PeerChange::Favorite(false),
                Timestamp::new(2_000, 0),
                &[],
            )
            .unwrap();
        assert_eq!(store.favorite_peers().unwrap(), ["carol"]);
        let other = Store::open(
            &test_dir.path().join("client-2.db"),
            &Identity::try_generate().unwrap(),
        )
        .unwrap();
        assert_eq!(
            other.favorite_peers().unwrap(),
            [] as [std::string::String; 0]
        );
        assert!(Store::open(&path, &Identity::try_generate().unwrap()).is_err());
    }

    #[test]
    fn notes_survive_reopen_and_clear_without_replaying_old_text() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let path = test_dir.path().join("client-1.db");
        let owner = Identity::try_generate().unwrap();
        let store = Store::open(&path, &owner).unwrap();
        assert_eq!(store.contact_note("bob").unwrap(), "");
        store
            .apply_peer_change(
                "bob",
                &PeerChange::Note("Case\nLine".into()),
                10u64.into(),
                &[1; 32],
            )
            .unwrap();
        drop(store);
        let mut store = Store::open(&path, &owner).unwrap();
        assert_eq!(store.contact_note("bob").unwrap(), "Case\nLine");
        let invalid = PeerChange::Note("x".repeat(crate::chat::MAX_NOTE_CHARS + 1));
        let write = prepare_put(&[7; 32], vec![1]).unwrap();
        assert!(matches!(
            store.stage_peer_change("bob", &invalid, 11, b"sealed", &[write], &[1; 32]),
            Err(Error::InvalidSetting)
        ));
        assert!(store.due_outbound(0).unwrap().is_empty());
        assert!(store.sealed_device().unwrap().is_none());
        assert_eq!(store.contact_note("bob").unwrap(), "Case\nLine");
        store
            .apply_peer_change(
                "bob",
                &PeerChange::Note(String::new()),
                12u64.into(),
                &[1; 32],
            )
            .unwrap();
        assert!(!store
            .receive_peer_change("bob", &PeerChange::Note("old".into()), 10, 0, &[2; 32])
            .unwrap());
        assert_eq!(store.contact_note("bob").unwrap(), "");
        let other = Store::open(
            &test_dir.path().join("client-2.db"),
            &Identity::try_generate().unwrap(),
        )
        .unwrap();
        assert_eq!(other.contact_note("bob").unwrap(), "");
        assert!(Store::open(&path, &Identity::try_generate().unwrap()).is_err());
    }

    #[test]
    fn an_own_change_applies_and_stages_in_one_commit() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let alice = Identity::try_generate().unwrap();
        let mut store = Store::open(&test_dir.path().join("client-1.db"), &alice).unwrap();
        let at = store.tick(1_000).unwrap();
        store
            .apply_peer_change("bob", &PeerChange::Muted(true), at, &[])
            .unwrap();
        assert!(store.muted("bob").unwrap());

        let write = prepare_put(&[7; 32], vec![1]).unwrap();
        let hlc = store.tick(1_001).unwrap().into();
        let change = PeerChange::Blocked(true);
        store
            .stage_peer_change(
                "bob",
                &change,
                hlc,
                b"sealed",
                std::slice::from_ref(&write),
                &[],
            )
            .unwrap();
        assert!(store.blocked("bob").unwrap());
        assert_eq!(store.sealed_device().unwrap(), Some(b"sealed".to_vec()));
        assert_eq!(store.due_outbound(0).unwrap().len(), 1);
    }

    #[test]
    fn block_and_mute_are_independent_and_survive_reopen() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let path = test_dir.path().join("client-1.db");
        let alice = Identity::try_generate().unwrap();
        let store = Store::open(&path, &alice).unwrap();
        assert!(!store.blocked("bob").unwrap());
        store.set_blocked("bob", true).unwrap();
        store.set_muted("carol", true).unwrap();
        store.set_blocked("carol", true).unwrap();
        store.set_blocked("carol", false).unwrap();
        drop(store);
        let store = Store::open(&path, &alice).unwrap();
        assert!(store.blocked("bob").unwrap());
        assert!(!store.muted("bob").unwrap());
        assert!(store.muted("carol").unwrap());
        assert!(!store.blocked("carol").unwrap());
        assert_eq!(store.blocked_peers().unwrap(), ["bob"]);
    }

    // Bob's verified profile listing one device per generation in `generations`.
    fn bob(identity: &Identity, generations: &[u64]) -> VerifiedProfile {
        bob_at(identity, generations, 1)
    }

    fn bob_at(identity: &Identity, generations: &[u64], version: u64) -> VerifiedProfile {
        let mut devices: Vec<_> = generations
            .iter()
            .map(|generation| {
                let key = Identity::try_generate().unwrap().public_key();
                let device = Device::new(identity, key, *generation).unwrap();
                (key_hash(&key), device.certificate().clone())
            })
            .collect();
        devices.sort_by_key(|(mailbox, _)| *mailbox);
        let profile = Profile {
            version,
            name: "Bob".into(),
            devices: devices.into_iter().map(|(_, signed)| signed).collect(),
            ..Default::default()
        };
        dyapp_profile::verify(&profile.sign(identity)).unwrap()
    }

    #[test]
    fn a_local_name_replaces_the_public_name_and_survives_reopen() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let path = test_dir.path().join("client-1.db");
        let alice = Identity::try_generate().unwrap();
        let store = Store::open(&path, &alice).unwrap();
        let bob_id = Identity::try_generate().unwrap();
        let mut bob = bob(&bob_id, &[1]);
        let id = bob.peer_id.clone();
        assert_eq!(
            store.contact_name(&bob).unwrap(),
            ContactName::Public {
                name: "Bob".into(),
                verified: false
            }
        );
        store.set_blocked(&id, true).unwrap();
        store.set_local_name(&id, "Боб с работы").unwrap();
        assert!(matches!(
            store.set_local_name(&id, "B\u{202E}ob"),
            Err(Error::InvalidName)
        ));
        assert!(matches!(
            store.set_local_name(&id, &"x".repeat(65)),
            Err(Error::InvalidName)
        ));
        drop(store);
        let store = Store::open(&path, &alice).unwrap();
        assert!(store.blocked(&id).unwrap());
        assert_eq!(
            store.contact_name(&bob).unwrap(),
            ContactName::Local("Боб с работы".into())
        );
        store.set_local_name(&id, "").unwrap();
        assert_eq!(store.local_name(&id).unwrap(), "");
        bob.profile.name.clear();
        assert_eq!(store.contact_name(&bob).unwrap(), ContactName::Unnamed);
    }

    fn photographed_contact(identity: &Identity) -> VerifiedProfile {
        let base = bob(identity, &[1]);
        let profile = Profile {
            photos: vec![dyapp_profile::Photo {
                full: vec![vec![1; 32]],
                thumbnail: vec![2; 32],
            }],
            ..base.profile
        };
        dyapp_profile::verify(&profile.sign(identity)).unwrap()
    }

    #[test]
    fn contact_projection_preserves_local_fallback_public_mark_and_cached_photo() {
        let dir = dyapp_test_support::test_dir().unwrap();
        let store = Store::open(
            &dir.path().join("contact-view.db"),
            &Identity::try_generate().unwrap(),
        )
        .unwrap();
        let identity = Identity::try_generate().unwrap();
        let profile = photographed_contact(&identity);
        let id = &profile.peer_id;
        let read = |cached| store.contact_view(id, cached).unwrap();
        let expected = |name: &str, verified, photo| super::ContactView {
            name: name.to_owned(),
            verified,
            photo,
        };
        assert_eq!(read(None), expected("", None, Vec::new()));
        assert_eq!(
            read(Some(&profile)),
            expected("Bob", Some(false), vec![2; 32])
        );
        store.set_verified(&profile).unwrap();
        assert_eq!(
            read(Some(&profile)),
            expected("Bob", Some(true), vec![2; 32])
        );
        store.set_local_name(id, "Local").unwrap();
        assert_eq!(read(Some(&profile)), expected("Local", None, vec![2; 32]));
        assert_eq!(read(None), expected("Local", None, Vec::new()));
        store.set_local_name(id, "").unwrap();
        assert_eq!(read(None), expected("", None, Vec::new()));
        let nameless = dyapp_profile::verify(
            &Profile {
                version: profile.profile.version + 1,
                name: String::new(),
                ..profile.profile.clone()
            }
            .sign(&identity),
        )
        .unwrap();
        assert_eq!(read(Some(&nameless)), expected("", None, vec![2; 32]));
    }

    #[test]
    fn a_device_added_to_a_verified_contact_clears_the_mark() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let path = test_dir.path().join("client-1.db");
        let store = Store::open(&path, &Identity::try_generate().unwrap()).unwrap();
        let bob_id = Identity::try_generate().unwrap();
        let two = bob(&bob_id, &[1, 2]);
        assert!(!store.verified(&two).unwrap());
        store.set_verified(&two).unwrap();
        assert!(store.verified(&two).unwrap());
        assert_eq!(
            store.contact_name(&two).unwrap(),
            ContactName::Public {
                name: "Bob".into(),
                verified: true
            }
        );

        store.clear_verified(&two.peer_id).unwrap();
        assert!(!store.verified(&two).unwrap());
        store.set_verified(&two).unwrap();

        // Dropping a device keeps the mark; a new one clears it for good.
        let mut one = two.clone();
        one.profile.devices.truncate(1);
        assert!(store.verified(&one).unwrap());
        let three = bob(&bob_id, &[3]);
        assert!(!store.verified(&three).unwrap());
        assert!(!store.verified(&two).unwrap());
    }

    #[test]
    fn only_a_current_profile_with_an_unseen_device_raises_a_durable_notice() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let path = test_dir.path().join("client-1.db");
        let alice = Identity::try_generate().unwrap();
        let store = Store::open(&path, &alice).unwrap();
        let bob_id = Identity::try_generate().unwrap();
        let verified = bob_at(&bob_id, &[1], 5);
        let peer = verified.peer_id.clone();

        // An older profile proves no change.
        store.set_verified(&verified).unwrap();
        assert!(store.verified(&bob_at(&bob_id, &[2], 4)).unwrap());
        assert!(!store.new_device(&peer).unwrap());

        // The same version with another device is a signed fork, not stale data.
        let added = bob_at(&bob_id, &[2], 5);
        assert!(!store.verified(&added).unwrap());
        assert!(store.new_device(&peer).unwrap());
        drop(store);
        let store = Store::open(&path, &alice).unwrap();
        assert!(store.new_device(&peer).unwrap());
        assert!(!store.verified(&verified).unwrap());
        store.acknowledge_new_device(&peer).unwrap();
        assert!(!store.new_device(&peer).unwrap());
        assert!(!store.verified(&verified).unwrap());

        // Checking again ends a raised notice too.
        store.set_verified(&verified).unwrap();
        assert!(!store.verified(&added).unwrap());
        store.set_verified(&added).unwrap();
        assert!(store.verified(&added).unwrap());
        assert!(!store.new_device(&peer).unwrap());
    }

    fn assert_removed_device_notice(
        store: &Store,
        added: &VerifiedProfile,
        linked: &mut VerifiedProfile,
    ) {
        // A device removed by a newer profile is new again when it returns.
        let mut removed = added.clone();
        removed.profile.version = 8;
        assert!(!store.verified(&removed).unwrap());
        assert!(!store.new_device(&removed.peer_id).unwrap());
        linked.profile.version = 9;
        assert!(!store.verified(linked).unwrap());
        assert!(store.new_device(&linked.peer_id).unwrap());
    }

    #[test]
    fn a_contact_never_verified_gets_the_notice_once_per_change() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let path = test_dir.path().join("client-1.db");
        let alice = Identity::try_generate().unwrap();
        let store = Store::open(&path, &alice).unwrap();
        let bob_id = Identity::try_generate().unwrap();
        let first = bob_at(&bob_id, &[1], 5);
        let peer = first.peer_id.clone();

        // A first contact and an older profile raise nothing, across a restart too.
        assert!(!store.verified(&first).unwrap());
        assert!(!store.new_device(&peer).unwrap());
        drop(store);
        let store = Store::open(&path, &alice).unwrap();
        assert!(!store.verified(&bob_at(&bob_id, &[2], 4)).unwrap());
        assert!(!store.new_device(&peer).unwrap());

        // A newer profile raises a notice that survives a restart and marks nothing verified.
        let added = bob_at(&bob_id, &[2], 6);
        assert!(!store.verified(&added).unwrap());
        assert!(store.new_device(&peer).unwrap());
        drop(store);
        let store = Store::open(&path, &alice).unwrap();
        assert!(store.new_device(&peer).unwrap());
        assert!(!store.verified(&added).unwrap());

        // The acknowledged change stays quiet, however often the profile is read.
        store.acknowledge_new_device(&peer).unwrap();
        assert!(!store.verified(&added).unwrap());
        assert!(!store.new_device(&peer).unwrap());

        // The next link is a new change, even with the mark taken back by hand.
        let mut linked = added.clone();
        linked.profile.version = 7;
        let more = bob_at(&bob_id, &[3], 7).profile.devices;
        linked.profile.devices.extend(more);
        store.set_verified(&added).unwrap();
        store.clear_verified(&peer).unwrap();
        assert!(!store.verified(&linked).unwrap());
        assert!(store.new_device(&peer).unwrap());
        store.acknowledge_new_device(&peer).unwrap();

        assert_removed_device_notice(&store, &added, &mut linked);
    }
}
