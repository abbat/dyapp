//! The profile publish window for search nodes, which take at most one profile update per key
//! every 10 minutes (a tombstone at once). The newest edit is held until the window ends, also
//! across app restarts.

use super::{Error, Store};
use dyapp_identity::SignedRecord;
use prost::Message;
use rusqlite::{params, OptionalExtension, Transaction, TransactionBehavior};

const KEY: &str = "search_publish";
const BEAT_KEY: &str = "search_heartbeat";
/// Seconds between two profile publishes to search.
const WINDOW: u64 = 600;

// `last_sent` and `hold_until` in Unix seconds, and the held record, if any.
#[derive(Default, PartialEq)]
pub(super) struct State {
    pub(super) last_sent: u64,
    pub(super) hold_until: u64,
    pub(super) pending: Option<SignedRecord>,
}

impl State {
    // Withdrawal bypasses the update window, but still respects explicit server backoff.
    pub(super) fn ready_at(&self) -> u64 {
        let tombstone = self.pending.as_ref().is_some_and(|record| {
            dyapp_profile::Profile::decode(record.payload.as_slice()).is_ok_and(|p| p.deleted)
        });
        if tombstone {
            return self.hold_until;
        }
        self.hold_until.max(self.last_sent.saturating_add(WINDOW))
    }
}

/// One consistent local visibility/search-queue snapshot, not proof of network-wide removal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchVisibility {
    /// Current local draft version, zero before its first save.
    pub version: u64,
    /// Current local visibility intent.
    pub hidden: bool,
    /// Whether signed search publication remains queued.
    pub search_pending: bool,
}

impl Store {
    /// Read visibility and search-pending state in one SQLite snapshot without writing.
    ///
    /// # Errors
    /// Returns malformed stored state, nested transaction or database errors.
    pub fn search_visibility(&self) -> Result<SearchVisibility, Error> {
        let snapshot = Transaction::new_unchecked(&self.db, TransactionBehavior::Deferred)?;
        let state = SearchVisibility {
            version: self.profile_draft()?.map_or(0, |draft| draft.version),
            hidden: self.profile_hidden()?,
            search_pending: self.search_projection()?.0.pending.is_some(),
        };
        snapshot.commit()?;
        Ok(state)
    }

    /// The held profile once the window has ended at Unix second `now`; ask again after an edit
    /// and on app start.
    ///
    /// # Errors
    ///
    /// Returns an error if the saved publication state is malformed or unsupported,
    /// or reading it from the database fails.
    pub fn due_search_profile(&self, now: u64) -> Result<Option<SignedRecord>, Error> {
        let (state, _) = self.search_projection()?;
        let ready = now >= state.ready_at();
        Ok(state.pending.filter(|_| ready))
    }

    /// Minutes, rounded up, until held changes reach search, or `None` with nothing held.
    ///
    /// # Errors
    ///
    /// Returns an error if the saved publication state is malformed or unsupported,
    /// or reading it from the database fails.
    pub fn search_profile_minutes_left(&self, now: u64) -> Result<Option<u64>, Error> {
        let (state, _) = self.search_projection()?;
        let left = state.ready_at().saturating_sub(now).div_ceil(60);
        Ok(state.pending.map(|_| left))
    }

    /// Whether a search heartbeat is due at Unix second `now`: the first one at once, then one at
    /// a random second of each next UTC day, so the time a node sees does not follow app use.
    ///
    /// # Errors
    ///
    /// Returns an error if reading the heartbeat setting fails or its stored value
    /// has an invalid length.
    pub fn search_heartbeat_due(&self, now: u64) -> Result<bool, Error> {
        let value: Option<Vec<u8>> = self
            .db
            .query_row(
                "SELECT `value` FROM `settings` WHERE `key` = ?1 AND `format_version` = 1",
                [BEAT_KEY],
                |row| row.get(0),
            )
            .optional()?;
        let Some(value) = value else {
            return Ok(true);
        };
        let next: [u8; 8] = value.try_into().map_err(|_| Error::InvalidSetting)?;
        Ok(now >= u64::from_be_bytes(next))
    }

    /// Record that a search node accepted a heartbeat at `now`; the next one is due at a random
    /// second of the next UTC day.
    ///
    /// # Errors
    ///
    /// Returns an error if generating randomness or writing the heartbeat setting
    /// to the database fails.
    pub fn search_heartbeat_sent(&self, now: u64) -> Result<(), Error> {
        let mut random = [0; 8];
        getrandom::fill(&mut random).map_err(|_| Error::Random)?;
        let next = (now / 86_400)
            .saturating_add(1)
            .saturating_mul(86_400)
            .saturating_add(u64::from_be_bytes(random).checked_rem(86_400).unwrap_or(0));
        self.db.execute(
            "INSERT INTO `settings` (`key`, `format_version`, `value`) VALUES (?1, 1, ?2)
             ON CONFLICT (`key`) DO UPDATE SET `format_version` = 1, `value` = `excluded`.`value`",
            params![BEAT_KEY, next.to_be_bytes().to_vec()],
        )?;
        Ok(())
    }

    pub(super) fn search_publish(&self) -> Result<State, Error> {
        let value: Option<(i64, Vec<u8>)> = self
            .db
            .query_row(
                "SELECT `format_version`, `value` FROM `settings` WHERE `key` = ?1",
                [KEY],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let Some((format, value)) = value else {
            return Ok(State::default());
        };
        if format != 1 {
            return Err(Error::InvalidSetting);
        }
        let (last_sent, rest) = value.split_first_chunk().ok_or(Error::InvalidSetting)?;
        let (hold_until, record) = rest.split_first_chunk().ok_or(Error::InvalidSetting)?;
        let pending = if record.is_empty() {
            None
        } else {
            Some(SignedRecord::decode(record).map_err(|_| Error::InvalidSetting)?)
        };
        Ok(State {
            last_sent: u64::from_be_bytes(*last_sent),
            hold_until: u64::from_be_bytes(*hold_until),
            pending,
        })
    }

    pub(super) fn set_search_publish(&self, state: &State) -> Result<(), Error> {
        let mut value = [
            state.last_sent.to_be_bytes(),
            state.hold_until.to_be_bytes(),
        ]
        .concat();
        if let Some(record) = &state.pending {
            value.extend(record.encode_to_vec());
        }
        self.db.execute(
            "INSERT INTO `settings` (`key`, `format_version`, `value`) VALUES (?1, 1, ?2)
             ON CONFLICT (`key`) DO UPDATE SET `format_version` = 1, `value` = `excluded`.`value`",
            params![KEY, value],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::store::{Error, Store};
    use dyapp_identity::{Identity, SignedRecord};
    use dyapp_profile::Profile;
    use std::time::Duration;

    fn profile(identity: &Identity, version: u64) -> SignedRecord {
        Profile {
            version,
            ..Profile::default()
        }
        .sign(identity)
    }

    #[test]
    fn holds_edits_within_the_window_and_merges_them_across_restart() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let (path, alice) = (
            test_dir.path().join("client-1.db"),
            Identity::try_generate().unwrap(),
        );
        let store = Store::open(&path, &alice).unwrap();
        assert_eq!(store.search_profile_minutes_left(1000).unwrap(), None);
        let first = profile(&alice, 1);
        store.hold_search_profile(&first).unwrap();
        assert_eq!(store.due_search_profile(1000).unwrap(), Some(first.clone()));
        assert_eq!(store.search_profile_minutes_left(1000).unwrap(), Some(0));
        store.search_profile_sent(&first, 1000).unwrap();
        assert_eq!(store.due_search_profile(1000).unwrap(), None);

        for version in [2, 3] {
            store
                .hold_search_profile(&profile(&alice, version))
                .unwrap();
        }
        assert_eq!(store.due_search_profile(1599).unwrap(), None);
        assert_eq!(store.search_profile_minutes_left(1001).unwrap(), Some(10));
        assert_eq!(store.search_profile_minutes_left(1541).unwrap(), Some(1));
        drop(store);

        // Closed during the window: the newest edit is sent on the next start.
        let store = Store::open(&path, &alice).unwrap();
        let third = profile(&alice, 3);
        assert_eq!(store.due_search_profile(1600).unwrap(), Some(third.clone()));
        // An edit made while the third was in flight stays held.
        let fourth = profile(&alice, 4);
        store.hold_search_profile(&fourth).unwrap();
        store.search_profile_sent(&third, 1600).unwrap();
        assert_eq!(store.due_search_profile(2200).unwrap(), Some(fourth));
    }

    #[test]
    fn rate_limited_keeps_the_profile_held_for_retry_after() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let alice = Identity::try_generate().unwrap();
        let store = Store::open(&test_dir.path().join("client-1.db"), &alice).unwrap();
        let first = profile(&alice, 1);
        store.hold_search_profile(&first).unwrap();
        let retry = Duration::from_millis(120_001);
        store.search_profile_rate_limited(1000, retry).unwrap();
        assert_eq!(store.due_search_profile(1120).unwrap(), None);
        assert_eq!(store.search_profile_minutes_left(1000).unwrap(), Some(3));
        assert_eq!(store.due_search_profile(1121).unwrap(), Some(first.clone()));
        // Once sent, the 10-minute window counts from then.
        store.search_profile_sent(&first, 1121).unwrap();
        store.hold_search_profile(&profile(&alice, 2)).unwrap();
        assert_eq!(store.due_search_profile(1720).unwrap(), None);
        assert!(store.due_search_profile(1721).unwrap().is_some());
        // Whole seconds are not rounded up.
        store
            .search_profile_rate_limited(1700, Duration::from_secs(100))
            .unwrap();
        assert_eq!(store.due_search_profile(1799).unwrap(), None);
        assert!(store.due_search_profile(1800).unwrap().is_some());
    }

    #[test]
    fn heartbeat_is_due_once_a_day_at_a_random_time() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let store = Store::open(
            &test_dir.path().join("client-1.db"),
            &Identity::try_generate().unwrap(),
        )
        .unwrap();
        assert!(store.search_heartbeat_due(86_400).unwrap());
        for day in 1..4 {
            // Ten app opens a day, the last one at the day's final second, send exactly one.
            let mut sent = 0;
            for now in (0..10).map(|n| day * 86_400 + n * 8_640 + 8_639) {
                if store.search_heartbeat_due(now).unwrap() {
                    store.search_heartbeat_sent(now).unwrap();
                    sent += 1;
                }
            }
            assert_eq!(sent, 1, "day {day}");
            assert!(!store.search_heartbeat_due((day + 1) * 86_400 - 1).unwrap());
        }
        assert!(store.search_heartbeat_due(5 * 86_400).unwrap());
        store
            .db
            .execute(
                "UPDATE `settings` SET `value` = x'00' WHERE `key` = 'search_heartbeat'",
                [],
            )
            .unwrap();
        assert!(matches!(
            store.search_heartbeat_due(0),
            Err(Error::InvalidSetting)
        ));
    }

    #[test]
    fn rejects_a_corrupt_setting() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let alice = Identity::try_generate().unwrap();
        let store = Store::open(&test_dir.path().join("client-1.db"), &alice).unwrap();
        store
            .db
            .execute(
                "INSERT INTO `settings` (`key`, `format_version`, `value`)
                 VALUES ('search_publish', 1, x'00')",
                [],
            )
            .unwrap();
        assert!(matches!(
            store.due_search_profile(0),
            Err(Error::InvalidSetting)
        ));
    }
}
