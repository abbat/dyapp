//! Profile and mailbox stores, and the SQLite helpers shared by every store.

use crate::error::{BootstrapError, Result};
use dyapp_identity::SignedRecord;
use dyapp_profile::VerifiedProfile;
use prost::Message;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

/// Maximum SQLite string or blob size: above the 6 MiB media ceiling, including signed framing.
pub(crate) const MAX_VALUE_BYTES: i32 = 8 * 1024 * 1024;
/// Corrupt local databases must not turn maintenance scans into unbounded vectors.
pub(crate) const MAX_RESULT_ROWS: usize = 100_000;

pub(crate) fn bound_values(db: &Connection) -> rusqlite::Result<()> {
    db.set_limit(
        rusqlite::limits::Limit::SQLITE_LIMIT_LENGTH,
        MAX_VALUE_BYTES,
    )
    .map(drop)
}

pub(crate) fn check_result_size(len: usize, limit: usize) -> Result<()> {
    if len < limit {
        Ok(())
    } else {
        Err(storage_error(format!("stored result exceeds {limit} rows")))
    }
}

pub(crate) fn collect_bounded<T>(
    rows: impl IntoIterator<Item = rusqlite::Result<T>>,
    limit: usize,
) -> Result<Vec<T>> {
    let mut values = Vec::new();
    for row in rows {
        check_result_size(values.len(), limit)?;
        values.push(row.map_err(storage_error)?);
    }
    Ok(values)
}
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

#[path = "storage/envelopes.rs"]
mod envelopes;
pub use envelopes::{NewEnvelope, Put};
#[path = "storage/group_topics.rs"]
mod group_topics;
pub use group_topics::TopicPage;
#[path = "storage/keypackages.rs"]
mod keypackages;
#[path = "storage/revocations.rs"]
mod revocations;
pub use revocations::MAX_REVOKED;

type EnvelopePage = (Vec<SignedRecord>, bool, Option<(i64, i64)>);

/// One SQLite file per data type in the storage directory.
// shortcut: one connection per store behind a mutex; a reader pool if reads contend.
pub struct BootstrapStore {
    profiles: Mutex<Connection>,
    messages: Mutex<Connection>,
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "map_err transfers ownership of its source error into this adapter"
)]
pub(crate) fn storage_error(error: impl ToString) -> BootstrapError {
    BootstrapError::StorageError(error.to_string())
}

/// Opens a store file and creates `schema`. The format has no versions before the first release:
/// a file with a nonzero `PRAGMA user_version` is from a newer dyappd and is refused.
pub(crate) fn open(path: &Path, schema: &[&'static str]) -> Result<Mutex<Connection>> {
    let db = Connection::open(path).map_err(storage_error)?;
    bound_values(&db).map_err(storage_error)?;
    let version: i64 = db
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(storage_error)?;
    if version != 0 {
        return Err(storage_error(format!(
            "{} has store format {version}, this dyappd knows up to 0; run a newer dyappd",
            path.display()
        )));
    }
    // auto_vacuum takes effect only before the first table is created.
    db.execute_batch(
        "PRAGMA auto_vacuum = INCREMENTAL; PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;",
    )
    .map_err(storage_error)?;
    db.pragma_update(None, "journal_size_limit", WAL_LIMIT)
        .map_err(storage_error)?;
    for ddl in schema {
        db.execute_batch(ddl).map_err(storage_error)?;
    }
    Ok(Mutex::new(db))
}

/// `last_seen`: node time of a newer publish, or the latest validated heartbeat time.
const PROFILES: &str = "CREATE TABLE IF NOT EXISTS `profiles` (
         `peer_id` TEXT PRIMARY KEY,
         `record` BLOB NOT NULL,
         `live` INTEGER NOT NULL,
         `last_seen` INTEGER NOT NULL
     );
     CREATE INDEX IF NOT EXISTS `profiles_seen` ON `profiles` (`last_seen`);";

/// `seq` keeps arrival order; `size` is the stored record length; `class` is 1 for a signal, 0
/// for a message. The covering class index serves the per-class sums, the signal victim choice
/// and the mailbox lookups.
const ENVELOPES: &str = "CREATE TABLE IF NOT EXISTS `envelopes` (
         `seq` INTEGER PRIMARY KEY,
         `mailbox` BLOB NOT NULL,
         `id` BLOB NOT NULL,
         `record` BLOB NOT NULL,
         `size` INTEGER NOT NULL,
         `expires_at` INTEGER NOT NULL,
         `class` INTEGER NOT NULL DEFAULT 0,
         `token_key` BLOB,
         `via` BLOB NOT NULL DEFAULT x'',
         `source_group` BLOB NOT NULL DEFAULT x'',
         UNIQUE (`mailbox`, `id`)
     );
     CREATE INDEX IF NOT EXISTS `envelopes_expiry` ON `envelopes` (`expires_at`);
     CREATE INDEX IF NOT EXISTS `envelopes_class` ON `envelopes` (`mailbox`, `class`, `seq`, `size`);
";

const PROFILES_AFTER: &str =
    "SELECT `record` FROM `profiles` WHERE `live` AND `peer_id` > ? ORDER BY `peer_id` LIMIT ?";
const MAILBOXES_AFTER: &str = "SELECT DISTINCT `mailbox` FROM `envelopes` \
     WHERE `mailbox` > ? AND `expires_at` > ? ORDER BY `mailbox` LIMIT ?";
/// Bytes a WAL file is truncated to after a checkpoint.
const WAL_LIMIT: i64 = 64 * 1024 * 1024;

/// Steps a statement to the end: `incremental_vacuum` frees one page per step.
fn run_to_end(mut statement: rusqlite::Statement<'_>) -> Result<()> {
    let mut rows = statement.query([]).map_err(storage_error)?;
    while rows.next().map_err(storage_error)?.is_some() {}
    Ok(())
}

/// Frees at most `pages` unused pages, checkpoints and truncates the WAL, refreshes planner
/// statistics. Returns the free pages left.
pub(crate) fn maintain(db: &Connection, pages: u32) -> Result<i64> {
    // incremental_vacuum(0) would free the whole freelist in one go.
    // sql-format: incremental_vacuum accepts a computed integer, not a bound value.
    let vacuum = format!("PRAGMA incremental_vacuum({})", pages.max(1));
    for sql in [
        vacuum.as_str(),
        "PRAGMA wal_checkpoint(TRUNCATE)",
        "PRAGMA optimize",
    ] {
        run_to_end(db.prepare(sql).map_err(storage_error)?)?;
    }
    db.query_row("PRAGMA freelist_count", [], |row| row.get(0))
        .map_err(storage_error)
}

/// Bytes of live data in a store: pages in use.
pub(crate) fn used(db: &Connection) -> Result<u64> {
    let pragma = |sql: &'static str| -> Result<u64> {
        db.query_row(sql, [], |row| row.get::<_, i64>(0))
            .map(i64::unsigned_abs)
            .map_err(storage_error)
    };
    Ok(pragma("PRAGMA page_count")?
        .saturating_sub(pragma("PRAGMA freelist_count")?)
        .saturating_mul(pragma("PRAGMA page_size")?))
}

/// Rows deleted per eviction step and steps per call, so one call holds the lock briefly.
const EVICT_ROWS: u32 = 64;
const EVICT_STEPS: u32 = 64;

/// Executes a fixed deletion of the lowest rowids until the store holds less than `target` bytes
/// or the step budget runs out. The statement binds the per-step row limit as its sole argument.
fn evict(db: &Mutex<Connection>, delete: &'static str, target: u64) -> Result<usize> {
    let db = lock(db)?;
    let mut evicted = 0usize;
    for _ in 0..EVICT_STEPS {
        if used(&db)? < target {
            break;
        }
        let deleted = db.execute(delete, [EVICT_ROWS]).map_err(storage_error)?;
        if deleted == 0 {
            break;
        }
        evicted = evicted.saturating_add(deleted);
    }
    Ok(evicted)
}

/// Bytes of live data in a store and bytes free on its file system.
fn usage(db: &Mutex<Connection>) -> Result<(u64, u64)> {
    let db = lock(db)?;
    Ok((used(&db)?, free(db.path().unwrap_or_default())?))
}

/// Bytes free for this user on the file system of `path`.
///
/// # Errors
///
/// Returns an error if `path` contains a NUL byte or the filesystem free-space query fails.
pub fn free(path: &str) -> Result<u64> {
    free_platform(path)
}

#[cfg(unix)]
fn free_platform(path: &str) -> Result<u64> {
    let path = std::ffi::CString::new(path).map_err(storage_error)?;
    let mut fs = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: `path` is NUL-terminated and `fs` is written by statvfs before it is read.
    if unsafe { libc::statvfs(path.as_ptr(), fs.as_mut_ptr()) } != 0 {
        return Err(storage_error(std::io::Error::last_os_error()));
    }
    // SAFETY: statvfs returned 0, so it initialised `fs`.
    let fs = unsafe { fs.assume_init() };
    // The statvfs field types differ between targets.
    #[expect(
        clippy::useless_conversion,
        reason = "statvfs field types differ between targets"
    )]
    Ok(u64::from(fs.f_bavail).saturating_mul(u64::from(fs.f_frsize)))
}

#[cfg(windows)]
type FreeSpaceQuery = unsafe extern "system" fn(*const u16, *mut u64, *mut u64, *mut u64) -> i32;

#[cfg(windows)]
fn free_platform(path: &str) -> Result<u64> {
    free_platform_with(
        path,
        windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW,
    )
}

#[cfg(windows)]
fn free_platform_with(path: &str, query: FreeSpaceQuery) -> Result<u64> {
    use std::os::windows::ffi::OsStrExt;

    let path = Path::new(path);
    let metadata = std::fs::metadata(path).map_err(storage_error)?;
    let dir = if metadata.is_dir() {
        path
    } else {
        path.parent()
            .ok_or_else(|| storage_error("path has no parent directory"))?
    };
    let mut wide: Vec<u16> = dir.as_os_str().encode_wide().collect();
    if wide.contains(&0) {
        return Err(storage_error("path contains a NUL byte"));
    }
    wide.push(0);
    let mut available = 0;
    let mut total = 0;
    let mut volume_free = 0;
    // SAFETY: wide is NUL-terminated and lives through the call; all outputs are writable.
    // Only the first output respects caller disk quotas.
    if unsafe {
        query(
            wide.as_ptr(),
            &raw mut available,
            &raw mut total,
            &raw mut volume_free,
        )
    } == 0
    {
        return Err(storage_error(std::io::Error::last_os_error()));
    }
    Ok(available)
}

/// Panics if `EXPLAIN QUERY PLAN` shows a step that reads a table without an index.
#[cfg(test)]
pub(crate) fn assert_indexed(db: &Connection, sql: &str) {
    // sql-format: test-only EXPLAIN wrapper around authored SQL fixtures.
    let mut query = db.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
    let count = query.parameter_count();
    let steps: Vec<String> = query
        .query_map(rusqlite::params_from_iter(vec![0; count]), |row| row.get(3))
        .and_then(Iterator::collect)
        .unwrap();
    assert!(
        steps
            .iter()
            .all(|step| !step.starts_with("SCAN") || step.contains(" USING ")),
        "{steps:?}"
    );
}

pub(crate) fn lock<T>(db: &Mutex<T>) -> Result<MutexGuard<'_, T>> {
    db.lock().map_err(storage_error)
}

fn decode(bytes: &[u8]) -> Result<SignedRecord> {
    SignedRecord::decode(bytes).map_err(|e| BootstrapError::SerializationError(e.to_string()))
}

impl BootstrapStore {
    /// Opens `profiles.db` and `messages.db` in one directory.
    ///
    /// # Errors
    ///
    /// Returns an error if the directory cannot be created or either database cannot be opened
    /// and initialized with its supported schema.
    pub fn new(path: &str) -> Result<Self> {
        let dir = Path::new(path);
        std::fs::create_dir_all(dir).map_err(storage_error)?;
        Self::open(&dir.join("profiles.db"), &dir.join("messages.db"))
    }

    /// Opens or creates the profile and mailbox databases.
    ///
    /// # Errors
    ///
    /// Returns an error if either database cannot be opened, has an unsupported format version,
    /// or its schema or SQLite settings cannot be initialized.
    pub fn open(profiles: &Path, messages: &Path) -> Result<Self> {
        Ok(Self {
            profiles: open(profiles, &[PROFILES, keypackages::SCHEMA])?,
            messages: open(
                messages,
                &[ENVELOPES, envelopes::SCHEMA, revocations::SCHEMA],
            )?,
        })
    }

    /// The envelopes of a mailbox, messages first, then signals, oldest first in each: at most
    /// `limit`, and no more than `max_bytes` of records unless the first alone is larger.
    ///
    /// # Errors
    ///
    /// Returns an error if the mailbox database lock, envelope query or stored record decoding fails.
    pub fn fetch_envelopes(
        &self,
        mailbox: &[u8],
        limit: u32,
        max_bytes: u64,
    ) -> Result<(Vec<SignedRecord>, bool)> {
        let (records, more, _) = self.fetch_envelopes_after(mailbox, None, limit, max_bytes)?;
        Ok((records, more))
    }

    /// Fetch strictly after this holder's (class, sequence) position. The last returned
    /// position survives deletion of its row; a cursor from another holder is meaningless.
    ///
    /// # Errors
    ///
    /// Returns an error if the mailbox database lock, paginated query or stored record decoding fails.
    pub fn fetch_envelopes_after(
        &self,
        mailbox: &[u8],
        after: Option<(i64, i64)>,
        limit: u32,
        max_bytes: u64,
    ) -> Result<EnvelopePage> {
        let db = lock(&self.messages)?;
        let mut query = db
            .prepare(
                "SELECT `record`, `class`, `seq` FROM `envelopes`
                 WHERE `mailbox` = ?1 AND (`class`, `seq`) > (?2, ?3)
                 ORDER BY `class`, `seq` LIMIT ?4",
            )
            .map_err(storage_error)?;
        let (class, seq) = after.unwrap_or((-1, 0));
        let rows: Vec<(Vec<u8>, i64, i64)> = query
            .query_map(
                params![mailbox, class, seq, limit.saturating_add(1)],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .and_then(Iterator::collect)
            .map_err(storage_error)?;
        let total = rows.len();
        let mut bytes = 0u64;
        let mut records = Vec::new();
        let mut next = None;
        for (row, class, seq) in rows.into_iter().take(limit as usize) {
            bytes = bytes.saturating_add(row.len() as u64);
            if bytes > max_bytes && !records.is_empty() {
                break;
            }
            records.push(decode(&row)?);
            next = Some((class, seq));
        }
        let more = total > records.len();
        Ok((records, more, next))
    }

    /// The ids of the first `limit` envelopes of a mailbox in fetch order, without reading the
    /// records.
    ///
    /// # Errors
    ///
    /// Returns an error if the mailbox database lock or ordered envelope-ID query fails.
    pub fn envelope_ids(&self, mailbox: &[u8], limit: u32) -> Result<Vec<Vec<u8>>> {
        let db = lock(&self.messages)?;
        let mut query = db
            .prepare(
                "SELECT `id` FROM `envelopes` WHERE `mailbox` = ? ORDER BY `class`, `seq` LIMIT ?",
            )
            .map_err(storage_error)?;
        query
            .query_map(params![mailbox, limit], |row| row.get(0))
            .and_then(Iterator::collect)
            .map_err(storage_error)
    }

    /// Deletes envelopes from a mailbox; unknown ids are ignored.
    ///
    /// # Errors
    ///
    /// Returns an error if the mailbox database lock or acknowledgment transaction fails.
    pub fn ack_envelopes(&self, mailbox: &[u8], ids: &[Vec<u8>]) -> Result<()> {
        let mut db = lock(&self.messages)?;
        let tx = db.transaction().map_err(storage_error)?;
        for id in ids {
            tx.execute(
                "DELETE FROM `envelopes` WHERE `mailbox` = ? AND `id` = ?",
                params![mailbox, id],
            )
            .map_err(storage_error)?;
        }
        tx.commit().map_err(storage_error)
    }

    /// Verifies a signed profile and stores it if it is newer than the owner's stored version.
    /// A tombstone replaces the profile and prevents any later version while it is retained.
    ///
    /// # Errors
    ///
    /// Returns an error if the incoming or stored profile fails verification, the version is not
    /// newer, the owner was deleted, or profile locking, decoding or persistence fails.
    pub fn put_profile(&self, record: &SignedRecord) -> Result<VerifiedProfile> {
        self.put_profile_seen(record, crate::clock::Clock::system().timestamp())
    }

    /// [`Self::put_profile`] with the owner last seen at `last_seen`; a later stored time stays.
    ///
    /// # Errors
    ///
    /// Returns an error if the incoming or stored profile fails verification, the version is not
    /// newer, the owner was deleted, or profile locking, decoding or persistence fails.
    pub fn put_profile_seen(
        &self,
        record: &SignedRecord,
        last_seen: i64,
    ) -> Result<VerifiedProfile> {
        let verified = dyapp_profile::verify_storage(record)?;
        // The connection lock serialises the read-compare-write of profile versions.
        let db = lock(&self.profiles)?;
        let record_before = Self::profile(&db, &verified.peer_id)?;
        let current = record_before
            .as_ref()
            .map(dyapp_profile::verify_historical)
            .transpose()?;
        verified.check_newer(current.as_ref().map(|stored| stored.profile.version))?;
        verified.check_condition(record_before.as_ref())?;
        if current.is_some_and(|stored| stored.profile.deleted) {
            return Err(dyapp_profile::Error::Invalid("profile already deleted").into());
        }
        db.execute(
            // REPLACE gives a new rowid, moving the owner to the end of the eviction order.
            "INSERT OR REPLACE INTO `profiles` (`peer_id`, `record`, `live`, `last_seen`) \
             VALUES (?1, ?2, ?3, MAX(?4, COALESCE((SELECT `last_seen` FROM `profiles` \
             WHERE `peer_id` = ?1), ?4)))",
            params![
                verified.peer_id,
                record.encode_to_vec(),
                !verified.profile.deleted,
                last_seen
            ],
        )
        .map_err(storage_error)?;
        Ok(verified)
    }

    fn profile(db: &Connection, peer_id: &str) -> Result<Option<SignedRecord>> {
        db.query_row(
            "SELECT `record` FROM `profiles` WHERE `peer_id` = ?",
            [peer_id],
            |row| row.get::<_, Vec<u8>>(0),
        )
        .optional()
        .map_err(storage_error)?
        .map(|bytes| decode(&bytes))
        .transpose()
    }

    /// When the owner of `peer_id`'s stored profile was last seen.
    ///
    /// # Errors
    ///
    /// Returns an error if the profile database lock or liveness query fails.
    pub fn profile_last_seen(&self, peer_id: &str) -> Result<Option<i64>> {
        lock(&self.profiles)?
            .query_row(
                "SELECT `last_seen` FROM `profiles` WHERE `peer_id` = ?",
                [peer_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(storage_error)
    }

    /// The stored profile record of `peer_id`.
    ///
    /// # Errors
    ///
    /// Returns an error if the profile database lock, record query or stored record decoding fails.
    pub fn get_profile(&self, peer_id: &str) -> Result<Option<SignedRecord>> {
        Self::profile(&*lock(&self.profiles)?, peer_id)
    }

    /// Live profiles in key order; tombstones are skipped.
    ///
    /// # Errors
    ///
    /// Returns an error if the profile database lock, ordered query or stored record decoding fails.
    pub fn list_profiles(&self, skip: u32, limit: u32) -> Result<Vec<SignedRecord>> {
        let db = lock(&self.profiles)?;
        let mut query = db
            .prepare(
                "SELECT `record` FROM `profiles` WHERE `live` ORDER BY `peer_id` LIMIT ? OFFSET ?",
            )
            .map_err(storage_error)?;
        let records: Vec<Vec<u8>> = query
            .query_map([limit, skip], |row| row.get(0))
            .and_then(Iterator::collect)
            .map_err(storage_error)?;
        records.into_iter().map(|bytes| decode(&bytes)).collect()
    }

    /// Live profiles with a peer ID after `after`, in peer ID order; tombstones are skipped.
    ///
    /// # Errors
    ///
    /// Returns an error if the profile database lock, paginated query or stored record decoding fails.
    pub fn profiles_after(&self, after: &str, limit: u32) -> Result<Vec<SignedRecord>> {
        let db = lock(&self.profiles)?;
        let mut query = db.prepare(PROFILES_AFTER).map_err(storage_error)?;
        let records: Vec<Vec<u8>> = query
            .query_map(params![after, limit], |row| row.get(0))
            .and_then(Iterator::collect)
            .map_err(storage_error)?;
        records.into_iter().map(|bytes| decode(&bytes)).collect()
    }

    /// Mailboxes after `after` that hold an unexpired envelope, in mailbox order.
    ///
    /// # Errors
    ///
    /// Returns an error if the mailbox database lock or active-mailbox query fails.
    pub fn mailboxes_after(&self, after: &[u8], limit: u32) -> Result<Vec<Vec<u8>>> {
        self.mailboxes_after_at(after, limit, crate::clock::Clock::system().timestamp())
    }

    /// [`Self::mailboxes_after`] at `now`.
    ///
    /// # Errors
    ///
    /// Returns an error if the mailbox database lock or active-mailbox query fails.
    pub fn mailboxes_after_at(&self, after: &[u8], limit: u32, now: i64) -> Result<Vec<Vec<u8>>> {
        let db = lock(&self.messages)?;
        let mut query = db.prepare(MAILBOXES_AFTER).map_err(storage_error)?;
        query
            .query_map(params![after, now, limit], |row| row.get(0))
            .and_then(Iterator::collect)
            .map_err(storage_error)
    }

    /// Advances liveness to the validated, signed heartbeat time; false if no profile is stored.
    ///
    /// # Errors
    ///
    /// Returns an error if the profile database lock or liveness update fails.
    pub fn touch_profile(&self, peer_id: &str, now: i64) -> Result<bool> {
        let touched = lock(&self.profiles)?
            .execute(
                "UPDATE `profiles` SET `last_seen` = MAX(`last_seen`, ?) WHERE `peer_id` = ?",
                params![now, peer_id],
            )
            .map_err(storage_error)?;
        Ok(touched > 0)
    }

    /// Deletes profiles and tombstones whose owner was last seen at `cutoff` or before.
    ///
    /// # Errors
    ///
    /// Returns an error if the profile database lock or expired-profile deletion fails.
    pub fn expire_profiles(&self, cutoff: i64) -> Result<usize> {
        lock(&self.profiles)?
            .execute("DELETE FROM `profiles` WHERE `last_seen` <= ?", [cutoff])
            .map_err(storage_error)
    }

    /// Deletes envelopes, revoked keys and revokes expired at `now` (Unix seconds); returns how
    /// many envelopes.
    ///
    /// # Errors
    ///
    /// Returns an error if the mailbox database lock or expired envelope/revocation deletion fails.
    pub fn cleanup_expired(&self, now: i64) -> Result<usize> {
        let db = lock(&self.messages)?;
        for table in ["revoked", "revokes"] {
            // sql-format: table comes from the literal array above.
            db.execute(
                &format!("DELETE FROM `{table}` WHERE `expires_at` <= ?"),
                [now],
            )
            .map_err(storage_error)?;
        }
        db.execute("DELETE FROM `envelopes` WHERE `expires_at` <= ?", [now])
            .map_err(storage_error)
    }

    /// Runs the free `maintain` on each store, holding one store's lock at a time so a run stays short.
    /// Returns the free pages left in `profiles.db` and `messages.db`.
    ///
    /// # Errors
    ///
    /// Returns an error if either database lock, incremental vacuum, WAL checkpoint, planner
    /// refresh or remaining-free-page query fails.
    pub fn maintain(&self, pages: u32) -> Result<[i64; 2]> {
        Ok([
            maintain(&*lock(&self.profiles)?, pages)?,
            maintain(&*lock(&self.messages)?, pages)?,
        ])
    }

    /// Bytes used by `profiles.db`, and bytes free on its file system.
    ///
    /// # Errors
    ///
    /// Returns an error if the profile database lock, page-usage query or filesystem-space query fails.
    pub fn profiles_usage(&self) -> Result<(u64, u64)> {
        usage(&self.profiles)
    }

    /// Bytes used by `messages.db`, and bytes free on its file system.
    ///
    /// # Errors
    ///
    /// Returns an error if the mailbox database lock, page-usage query or filesystem-space query fails.
    pub fn messages_usage(&self) -> Result<(u64, u64)> {
        usage(&self.messages)
    }

    /// Deletes the profiles published longest ago until `profiles.db` holds less than `target`
    /// bytes: `INSERT OR REPLACE` gives a republished profile the highest rowid, so rowid order
    /// is publish order. Bounded per call; returns the profiles deleted.
    ///
    /// # Errors
    ///
    /// Returns an error if the profile database lock, page-usage query or bounded eviction fails.
    pub fn evict_profiles(&self, target: u64) -> Result<usize> {
        evict(
            &self.profiles,
            "DELETE FROM `profiles` WHERE `rowid` IN
             (SELECT `rowid` FROM `profiles` ORDER BY `rowid` LIMIT ?1)",
            target,
        )
    }

    /// Deletes the oldest envelopes (arrival order) until `messages.db` holds less than `target`
    /// bytes. A device that fetches and acks keeps its mailbox young, so the oldest envelopes are
    /// mostly those of mailboxes inactive longest.
    // shortcut: arrival order, not per-mailbox activity; a spam flood ages out undelivered mail
    // of inactive users first (ADR 0009 accepts this; spam defences are ADR 0008).
    ///
    /// # Errors
    ///
    /// Returns an error if the mailbox database lock, page-usage query or bounded eviction fails.
    pub fn evict_envelopes(&self, target: u64) -> Result<usize> {
        evict(
            &self.messages,
            "DELETE FROM `envelopes` WHERE `rowid` IN
             (SELECT `rowid` FROM `envelopes` ORDER BY `rowid` LIMIT ?1)",
            target,
        )
    }

    /// Takes and releases the write lock of every store.
    ///
    /// # Errors
    ///
    /// Returns an error if either database lock or its immediate write-lock probe fails.
    pub fn health_check(&self) -> Result<()> {
        for db in [&self.profiles, &self.messages] {
            lock(db)?
                .execute_batch("BEGIN IMMEDIATE; ROLLBACK;")
                .map_err(storage_error)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod released_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use dyapp_identity::Identity;
    use dyapp_profile::Profile;
    use uuid::Uuid;

    mod faults;
    mod interleavings;
    mod records;

    pub(super) fn temp_store(dir: &Path) -> BootstrapStore {
        BootstrapStore::new(dir.to_str().unwrap()).unwrap()
    }

    impl BootstrapStore {
        /// A tokenless put without a pool: true when stored.
        pub(super) fn put_plain(
            &self,
            mailbox: &[u8],
            id: &[u8],
            record: &SignedRecord,
            signal: bool,
            expires_at: i64,
            max_bytes: u64,
        ) -> Result<bool> {
            let envelope = NewEnvelope::new(mailbox, id, record, signal, expires_at);
            Ok(self.put_envelope(&envelope, max_bytes, None)? == Put::Stored)
        }
    }

    #[cfg(windows)]
    unsafe extern "system" fn quota_free_space(
        _path: *const u16,
        available: *mut u64,
        total: *mut u64,
        volume_free: *mut u64,
    ) -> i32 {
        // SAFETY: the query contract provides three writable output pointers.
        unsafe {
            *available = 7;
            *total = 100;
            *volume_free = 70;
        }
        1
    }

    #[cfg(windows)]
    #[test]
    fn free_space_reports_caller_available_bytes_under_quota() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let dir = test_dir.path().join("quota-free-space");
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(
            free_platform_with(dir.to_str().unwrap(), quota_free_space).unwrap(),
            7
        );
    }

    #[test]
    fn free_space_accepts_directories_and_files_and_rejects_invalid_paths() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let dir = test_dir
            .path()
            .join(format!("free-space-кириллица-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("store.db");
        std::fs::write(&file, b"probe").unwrap();
        // Capacity can change between queries; compare neither exact bytes nor a fixed size.
        assert!(free(dir.to_str().unwrap()).unwrap() > 0);
        assert!(free(file.to_str().unwrap()).unwrap() > 0);
        assert!(free(dir.join("missing").to_str().unwrap()).is_err());
        assert!(free("invalid\0path").is_err());
    }

    #[test]
    fn profiles_expire_after_the_owner_was_last_seen() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let dir = test_dir
            .path()
            .join("case-27307")
            .to_string_lossy()
            .into_owned();
        std::fs::create_dir_all(&dir).unwrap();
        let store = BootstrapStore::new(&dir).unwrap();
        let now = crate::clock::Clock::system().timestamp();
        let owner = Identity::try_generate().unwrap();
        let profile = Profile {
            version: 1,
            ..Profile::default()
        };
        store.put_profile(&profile.sign(&owner)).unwrap();
        assert_eq!(store.expire_profiles(now - 60).unwrap(), 0);
        assert!(store.touch_profile(&owner.peer_id(), now + 100).unwrap());
        assert!(!store.touch_profile("unknown", now).unwrap());
        assert_eq!(store.expire_profiles(now + 50).unwrap(), 0);
        assert!(store.get_profile(&owner.peer_id()).unwrap().is_some());
        assert_eq!(store.expire_profiles(now + 100).unwrap(), 1);
    }

    #[test]
    fn a_newer_store_file_is_refused_and_left_untouched() {
        use crate::{config::Search, deny::DenyStore, media::MediaStore, search::SearchIndex};
        type Open = fn(&Path) -> Result<()>;
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let stores: [(&str, Open); 5] = [
            ("profiles.db", |dir| {
                BootstrapStore::new(dir.to_str().unwrap()).map(drop)
            }),
            ("messages.db", |dir| {
                BootstrapStore::new(dir.to_str().unwrap()).map(drop)
            }),
            ("media.db", |dir| MediaStore::open(dir).map(drop)),
            ("deny.db", |dir| {
                DenyStore::open(&dir.join("deny.db")).map(drop)
            }),
            ("profiles-idx.db", |dir| {
                SearchIndex::open(&dir.join("profiles-idx.db"), &Search::default()).map(drop)
            }),
        ];
        for (file, open) in stores {
            let dir = test_dir.path().join(file);
            std::fs::create_dir_all(&dir).unwrap();
            open(&dir).unwrap();
            let path = dir.join(file);
            Connection::open(&path)
                .unwrap()
                .pragma_update(None, "user_version", 1)
                .unwrap();
            let before = std::fs::read(&path).unwrap();
            let error = open(&dir).err().unwrap().to_string();
            assert!(
                error.contains(file) && error.contains("format 1"),
                "{error}"
            );
            assert_eq!(std::fs::read(&path).unwrap(), before, "{file} changed");
        }
    }

    #[test]
    fn sqlite_value_limit_applies_to_corrupt_existing_rows() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let dir = test_dir
            .path()
            .join(format!("sqlite-value-limit-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("values.db");
        let schema = &["CREATE TABLE IF NOT EXISTS `values` (`value` BLOB NOT NULL);"];
        drop(open(&path, schema).unwrap());
        let raw = Connection::open(&path).unwrap();
        for size in [MAX_VALUE_BYTES, MAX_VALUE_BYTES + 1] {
            raw.execute("INSERT INTO `values` VALUES (zeroblob(?))", [size])
                .unwrap();
        }
        drop(raw);
        let db = open(&path, schema).unwrap().into_inner().unwrap();
        let valid = db
            .query_row(
                "SELECT `value` FROM `values` WHERE `rowid` = 1",
                [],
                |row| row.get::<_, Vec<u8>>(0),
            )
            .unwrap();
        assert_eq!(valid.len(), usize::try_from(MAX_VALUE_BYTES).unwrap());
        let error = db
            .query_row(
                "SELECT `value` FROM `values` WHERE `rowid` = 2",
                [],
                |row| row.get::<_, Vec<u8>>(0),
            )
            .unwrap_err();
        assert!(matches!(
            error,
            rusqlite::Error::SqliteFailure(error, _)
                if error.extended_code == rusqlite::ffi::SQLITE_TOOBIG
        ));
    }

    #[test]
    fn result_collection_accepts_the_boundary_and_rejects_one_more_row() {
        assert_eq!(collect_bounded((0..2).map(Ok), 2).unwrap(), vec![0, 1]);
        let error = collect_bounded((0..3).map(Ok), 2).unwrap_err();
        assert!(error.to_string().contains("exceeds 2 rows"));
    }

    #[test]
    fn the_envelope_lookups_use_the_class_index() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let dir = test_dir
            .path()
            .join("case-31627")
            .to_string_lossy()
            .into_owned();
        let store = BootstrapStore::new(&dir).unwrap();
        let db = lock(&store.messages).unwrap();
        // sql-format: test-only EXPLAIN wrapper around authored SQL fixtures.
        let plan = |sql: &str| -> String {
            db.prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
                .unwrap()
                .query_map([], |row| row.get::<_, String>(3))
                .unwrap()
                .collect::<std::result::Result<Vec<_>, _>>()
                .unwrap()
                .join("\n")
        };
        let sql = "SELECT COALESCE(SUM(`size`), 0) FROM `envelopes` WHERE `mailbox` = x'01' AND `class` = 0";
        let sum = plan(sql);
        assert!(
            sum.contains("USING COVERING INDEX envelopes_class"),
            "{sql}: {sum}"
        );
        for sql in [
            "SELECT `record` FROM `envelopes` WHERE `mailbox` = x'01' ORDER BY `class`, `seq` LIMIT 5",
            "SELECT `id` FROM `envelopes` WHERE `mailbox` = x'01' ORDER BY `class`, `seq` LIMIT 5",
            "DELETE FROM `envelopes` WHERE `mailbox` = x'01' AND `id` = x'02'",
        ] {
            let plan = plan(sql);
            assert!(
                !plan.contains("SCAN") && !plan.contains("TEMP B-TREE"),
                "{sql}: {plan}"
            );
        }
    }
}
