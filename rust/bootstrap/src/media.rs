//! Media blobs of the media role: one file per blob at `<dir>/aa/bb/<hash>`, and in `media.db`
//! which owner lists which blob. A blob listed by several owners is stored once and counts
//! against each owner's quota; its file goes when the last owner drops it.
//!
//! A chat attachment is a slot `r:<release hash>:<owner>` in `attachments`, listing its blobs in
//! `blobs` like an owner; the owner's puts and quota cover its slots. A slot goes on release or
//! expiry.
//!
//! A sharded blob assembled for a ranged get stays whole at `<dir>/cache/<hash>` until idle for
//! `limits.media_cache_minutes`; under the disk guard it goes before any list.

use crate::replication::MediaManifestExt;
mod catchup;
mod files;
mod history;
mod keeps;
pub use catchup::KeepHistoryProgress;
use files::{sql_size, sync_directory, write_aside_with};
pub use keeps::{KeepSnapshot, KeepUpdate};

use crate::storage::{collect_bounded, lock, open, storage_error, MAX_RESULT_ROWS};
use crate::Result;
use dyapp_identity::SignedRecord;
use dyapp_p2p_net::proto::{self, media_replica_put::Authorization};
use prost::Message;
use rusqlite::{params, Connection, OptionalExtension};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// What became of a put.
#[derive(Debug, PartialEq, Eq)]
pub enum Put {
    /// The blob, manifest or shard is stored.
    Stored,
    /// No keep of the owner lists the hash.
    NotListed,
    /// The owner's blobs would exceed the quota.
    OverQuota,
    /// The data does not match its hash, manifest or index.
    Invalid,
}

/// The outcome of an attach.
#[derive(Debug, PartialEq, Eq)]
pub enum Attached {
    /// Stored; the hashes not stored yet.
    Missing(Vec<Vec<u8>>),
    /// The owner already has the maximum of other attachments.
    Full,
    /// The release hash was released and the attachment has not expired yet.
    Released,
}

/// Media blob files and their ownership database.
pub struct MediaStore {
    dir: PathBuf,
    cache: PathBuf,
    // shortcut: one connection; puts hold it while writing at most 1 MiB, so pool if contention is measured.
    db: Mutex<Connection>,
    // shortcut: dropped past MAX_REMOVED, so an old repair is trusted for one interval; persist if that proves insufficient.
    removed: Mutex<Vec<Vec<u8>>>,
}

/// Most removed hashes waiting for the node to read them.
const MAX_REMOVED: usize = 4096;

fn hex(bytes: &[u8]) -> String {
    dyapp_identity::hex(bytes)
}

/// Rows of the owner `?1`: its keep and its attachments.
const OWNED: &str =
    "(`owner` = ?1 OR `owner` IN (SELECT `slot` FROM `attachments` WHERE `owner` = ?1))";

fn owner_usage(db: &Connection, owner: &str) -> Result<u64> {
    // sql-format: OWNED is the constant fragment above; owner remains bound.
    let used: i64 = db
        .query_row(
            &format!(
                "SELECT COALESCE((SELECT `history_bytes` FROM `owners` WHERE `owner` = ?1), 0) + COALESCE((SELECT `bytes` FROM `keep_pending` WHERE `owner` = ?1), 0) + COALESCE(SUM(COALESCE(`cost`, `size` * 5)), 0) FROM `blobs` WHERE {OWNED}"
            ),
            [owner],
            |row| row.get(0),
        )
        .map_err(storage_error)?;
    Ok(used.unsigned_abs())
}

fn whole_charge(
    db: &Connection,
    owner: &str,
    hash: &[u8],
    size: usize,
) -> Result<Option<(bool, u64)>> {
    // sql-format: OWNED is a constant fragment; owner and hash are bound.
    let (rows, stored): (i64, i64) = db.query_row(
        &format!("SELECT COUNT(*), COALESCE(MIN(`size` IS NOT NULL AND `hash` NOT IN (SELECT `hash` FROM `manifests`)), 0) FROM `blobs` WHERE `hash` = ?2 AND {OWNED}"),
        params![owner, hash], |row| Ok((row.get(0)?, row.get(1)?)),
    ).map_err(storage_error)?;
    if rows == 0 {
        return Ok(None);
    }
    let used = owner_usage(db, owner)?;
    // sql-format: OWNED is a constant fragment; owner and hash are bound.
    let previous: i64 = db.query_row(
        &format!("SELECT COALESCE(SUM(COALESCE(`cost`, `size` * 5)), 0) FROM `blobs` WHERE `hash` = ?2 AND {OWNED}"),
        params![owner, hash], |row| row.get(0),
    ).map_err(storage_error)?;
    let stored = stored == 1;
    let charge = if stored {
        used
    } else {
        used.saturating_sub(previous.unsigned_abs()).saturating_add(
            (size as u64)
                .saturating_mul(5)
                .saturating_mul(rows.unsigned_abs()),
        )
    };
    Ok(Some((stored, charge)))
}

/// Lists `hashes` for `owner`; returns those it has not stored yet.
fn list(tx: &Connection, owner: &str, hashes: &[Vec<u8>]) -> Result<Vec<Vec<u8>>> {
    let mut missing = Vec::new();
    for hash in hashes {
        tx.execute(
            "INSERT INTO `blobs` (`owner`, `hash`, `size`, `cost`) \
             VALUES (?1, ?2, (SELECT MAX(`size`) FROM `blobs` WHERE `hash` = ?2), (SELECT MAX(`cost`) FROM `blobs` WHERE `hash` = ?2)) \
             ON CONFLICT(`owner`, `hash`) DO UPDATE SET `size` = COALESCE(`blobs`.`size`, `excluded`.`size`), `cost` = COALESCE(`blobs`.`cost`, `excluded`.`cost`)",
            params![owner, hash],
        )
        .map_err(storage_error)?;
        let size: Option<i64> = tx
            .query_row(
                "SELECT `size` FROM `blobs` WHERE `owner` = ? AND `hash` = ?",
                params![owner, hash],
                |row| row.get(0),
            )
            .map_err(storage_error)?;
        if size.is_none() && !missing.contains(hash) {
            missing.push(hash.clone());
        }
    }
    Ok(missing)
}

fn hashes(db: &Connection, owner: &str) -> Result<Vec<Vec<u8>>> {
    let mut query = db
        .prepare("SELECT `hash` FROM `blobs` WHERE `owner` = ?")
        .map_err(storage_error)?;
    let rows = query
        .query_map([owner], |row| row.get::<_, Vec<u8>>(0))
        .map_err(storage_error)?;
    collect_bounded(rows, MAX_RESULT_ROWS)
}

/// The `dropped` hashes no row holds stored any more.
fn orphans(tx: &Connection, dropped: Vec<Vec<u8>>) -> Result<Vec<Vec<u8>>> {
    let mut orphans = Vec::new();
    for hash in dropped {
        let held: bool = tx
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM `blobs` WHERE `hash` = ?)",
                [&hash],
                |row| row.get(0),
            )
            .map_err(storage_error)?;
        if !held {
            tx.execute("DELETE FROM `shards` WHERE `hash` = ?", [&hash])
                .map_err(storage_error)?;
            tx.execute("DELETE FROM `manifests` WHERE `hash` = ?", [&hash])
                .map_err(storage_error)?;
            orphans.push(hash);
        }
    }
    Ok(orphans)
}

const KEEPS_AFTER: &str = "SELECT `owner`, `record` FROM `owners` \
     WHERE `owner` > ? AND `record` IS NOT NULL ORDER BY `owner` LIMIT ?";

/// Removes `path`; true if it was there.
fn remove_file(path: &Path) -> Result<bool> {
    match fs::remove_file(path) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(storage_error(e)),
    }
}

// `size` is NULL until a listed blob is put. Times are Unix seconds; record columns hold signatures.
const MEDIA_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS `owners` (
    `owner` TEXT PRIMARY KEY, `version` INTEGER NOT NULL, `last_seen` INTEGER NOT NULL, `record` BLOB,
    `history_bytes` INTEGER NOT NULL DEFAULT 0 CHECK (`history_bytes` >= 0)
);
CREATE INDEX IF NOT EXISTS `owners_seen` ON `owners` (`last_seen`);
CREATE TABLE IF NOT EXISTS `keep_history` (
    `owner` TEXT NOT NULL, `version` INTEGER NOT NULL CHECK (`version` > 0), `record` BLOB NOT NULL,
    PRIMARY KEY (`owner`, `version`)
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS `blobs` (
    `owner` TEXT NOT NULL, `hash` BLOB NOT NULL, `size` INTEGER, `cost` INTEGER,
    PRIMARY KEY (`owner`, `hash`)
);
CREATE INDEX IF NOT EXISTS `blobs_hash` ON `blobs` (`hash`);
CREATE TABLE IF NOT EXISTS `attachments` (
    `slot` TEXT PRIMARY KEY, `release` BLOB NOT NULL, `owner` TEXT NOT NULL,
    `expires` INTEGER NOT NULL, `created` INTEGER NOT NULL, `record` BLOB
);
CREATE INDEX IF NOT EXISTS `attachments_owner` ON `attachments` (`owner`);
CREATE INDEX IF NOT EXISTS `attachments_release` ON `attachments` (`release`);
CREATE INDEX IF NOT EXISTS `attachments_created` ON `attachments` (`created`);
CREATE TABLE IF NOT EXISTS `manifests` (`hash` BLOB PRIMARY KEY, `record` BLOB NOT NULL);
CREATE TABLE IF NOT EXISTS `shards` (`hash` BLOB NOT NULL, `idx` INTEGER NOT NULL,
    `data` BLOB NOT NULL, PRIMARY KEY (`hash`, `idx`));
CREATE TABLE IF NOT EXISTS `purges` (`id` INTEGER PRIMARY KEY CHECK (`id` = 1), `count` INTEGER NOT NULL);
INSERT OR IGNORE INTO `purges` (`id`, `count`) VALUES (1, 0);
CREATE TABLE IF NOT EXISTS `released` (`release` BLOB PRIMARY KEY, `expires` INTEGER NOT NULL) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS `released_expires` ON `released` (`expires`);
CREATE TABLE IF NOT EXISTS `cache` (`hash` BLOB PRIMARY KEY, `size` INTEGER NOT NULL,
    `read` INTEGER NOT NULL) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS `cache_read` ON `cache` (`read`);";

impl MediaStore {
    /// Opens `dir/media.db` with the blob files under `dir/data` and assembled ones under
    /// `dir/cache`.
    ///
    /// # Errors
    ///
    /// Returns an error if the blob directory cannot be created, the database cannot be opened
    /// with its supported schema, or the stored blob-size refresh fails.
    pub fn open(dir: &Path) -> Result<Self> {
        let (data, db) = (dir.join("data"), dir.join("media.db"));
        fs::create_dir_all(&data).map_err(storage_error)?;
        let db = open(&db, &[MEDIA_SCHEMA, catchup::SCHEMA])?;
        // Unreleased stores have no migration path; reject an older development schema early.
        lock(&db)?
            .prepare("SELECT `history_bytes` FROM `owners` LIMIT 0")
            .map_err(storage_error)?;
        // A blob listed again while already held takes its size.
        lock(&db)?
            .execute_batch(
                "UPDATE `blobs` SET `size` = (SELECT MAX(`held`.`size`) FROM `blobs` AS `held`
                                          WHERE `held`.`hash` = `blobs`.`hash`)
                 WHERE `size` IS NULL;",
            )
            .map_err(storage_error)?;
        let store = Self {
            dir: data,
            cache: dir.join("cache"),
            db,
            removed: Mutex::default(),
        };
        store.reconcile_missing()?;
        Ok(store)
    }

    pub(crate) fn path(&self, hash: &[u8]) -> PathBuf {
        let name = hex(hash);
        let first = name.get(..2).unwrap_or(name.as_str());
        let second = name.get(2..4).unwrap_or_default();
        self.dir.join(first).join(second).join(name)
    }

    /// Replaces the list for a newer version, or refreshes an identical list for a newer signed
    /// time. The caller validates time against the clock. Deletes orphan files and returns missing
    /// hashes; `None` means an older version, repeated time, or a conflicting same-version list.
    ///
    /// # Errors
    ///
    /// Returns an error if the version or time cannot fit storage, a database or removed-hash
    /// lock fails, the ownership transaction fails, or orphan files cannot be removed.
    pub fn keep(
        &self,
        owner: &str,
        version: u64,
        hashes: &[Vec<u8>],
        time: u64,
    ) -> Result<Option<Vec<Vec<u8>>>> {
        let keep = proto::MediaKeep {
            version,
            hashes: hashes.to_vec(),
            time,
        };
        self.keep_record(owner, &keep, None, &crate::config::Limits::default())
    }

    /// Persists the already-verified signature atomically with the latest keep.
    ///
    /// # Errors
    ///
    /// Returns an error if the version or time cannot fit storage, a database or removed-hash
    /// lock fails, the signed ownership transaction fails, or orphan files cannot be removed.
    pub fn keep_signed(
        &self,
        owner: &str,
        keep: &proto::MediaKeep,
        record: &SignedRecord,
    ) -> Result<Option<Vec<Vec<u8>>>> {
        self.keep_signed_with_limits(owner, keep, record, &crate::config::Limits::default())
    }

    /// Lists `hashes` for `owner` in the attachment released by the secret hashing to `release`,
    /// until `expires` (Unix seconds).
    ///
    /// # Errors
    ///
    /// Returns an error if attachment timestamps cannot fit storage, database locking or the
    /// attachment transaction fails.
    pub fn attach(
        &self,
        owner: &str,
        release: &[u8],
        hashes: &[Vec<u8>],
        expires: u64,
        created: u64,
        max: usize,
    ) -> Result<Attached> {
        self.attach_record(owner, release, hashes, (expires, created), max, None)
    }

    /// Like [`Self::attach`], and persists the already-verified signed `record` with the slot.
    ///
    /// # Errors
    ///
    /// Returns an error if attachment timestamps cannot fit storage, database locking or the
    /// signed attachment transaction fails.
    pub fn attach_signed(
        &self,
        owner: &str,
        attach: &proto::MediaAttach,
        expires: u64,
        max: usize,
        record: &SignedRecord,
    ) -> Result<Attached> {
        self.attach_record(
            owner,
            &attach.release,
            &attach.hashes,
            (expires, attach.created),
            max,
            Some(record),
        )
    }

    fn attach_record(
        &self,
        owner: &str,
        release: &[u8],
        hashes: &[Vec<u8>],
        (expires, created): (u64, u64),
        max: usize,
        record: Option<&SignedRecord>,
    ) -> Result<Attached> {
        let slot = format!("r:{}:{owner}", hex(release));
        let expires = i64::try_from(expires).map_err(storage_error)?;
        let created = i64::try_from(created).map_err(storage_error)?;
        let mut db = lock(&self.db)?;
        let tx = db.transaction().map_err(storage_error)?;
        let released: bool = tx
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM `released` WHERE `release` = ?)",
                [release],
                |row| row.get(0),
            )
            .map_err(storage_error)?;
        if released {
            return Ok(Attached::Released);
        }
        let others: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM `attachments` WHERE `owner` = ? AND `slot` != ?",
                params![owner, slot],
                |row| row.get(0),
            )
            .map_err(storage_error)?;
        if others.unsigned_abs() >= max as u64 {
            return Ok(Attached::Full);
        }
        // shortcut: replay renews expiry only to created + retention; change if that bound is revised.
        tx.execute(
            "INSERT OR REPLACE INTO `attachments` (`slot`, `release`, `owner`, `expires`, `created`, `record`) \
             VALUES (?, ?, ?, ?, ?, ?)",
            params![
                slot,
                release,
                owner,
                expires,
                created,
                record.map(Message::encode_to_vec)
            ],
        )
        .map_err(storage_error)?;
        tx.execute(
            "INSERT INTO `owners` (`owner`, `version`, `last_seen`) VALUES (?, 0, ?) \
             ON CONFLICT(`owner`) DO UPDATE SET `last_seen` = MAX(`owners`.`last_seen`, `excluded`.`last_seen`)",
            params![owner, created],
        )
        .map_err(storage_error)?;
        let missing = list(&tx, &slot, hashes)?;
        tx.commit().map_err(storage_error)?;
        Ok(Attached::Missing(missing))
    }

    /// A stored keep is authoritative even when a replica carries an older signed list.
    ///
    /// # Errors
    ///
    /// Returns an error if the database lock or ownership lookup fails.
    pub fn kept(&self, owner: &str, hash: &[u8]) -> Result<bool> {
        lock(&self.db)?
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM `blobs` WHERE `owner` = ? AND `hash` = ?)",
                params![owner, hash],
                |row| row.get(0),
            )
            .map_err(storage_error)
    }

    /// Owners after `after` with a signed keep, in owner order, and that keep.
    ///
    /// # Errors
    ///
    /// Returns an error if the database lock, ordered keep query or stored signed-record decoding fails.
    pub fn keeps_after(&self, after: &str, limit: u32) -> Result<Vec<(String, SignedRecord)>> {
        let db = lock(&self.db)?;
        let mut query = db.prepare(KEEPS_AFTER).map_err(storage_error)?;
        let rows: Vec<(String, Vec<u8>)> = query
            .query_map(params![after, limit], |row| Ok((row.get(0)?, row.get(1)?)))
            .and_then(Iterator::collect)
            .map_err(storage_error)?;
        rows.into_iter()
            .map(|(owner, bytes)| {
                let record = SignedRecord::decode(bytes.as_slice()).map_err(storage_error)?;
                Ok((owner, record))
            })
            .collect()
    }

    /// The signed keep of `owner`, if any.
    ///
    /// # Errors
    ///
    /// Returns an error if the database lock, owner query or stored signed-record decoding fails.
    pub fn keep_of(&self, owner: &str) -> Result<Option<SignedRecord>> {
        let bytes: Option<Option<Vec<u8>>> = lock(&self.db)?
            .query_row(
                "SELECT `record` FROM `owners` WHERE `owner` = ?",
                params![owner],
                |row| row.get(0),
            )
            .optional()
            .map_err(storage_error)?;
        bytes
            .flatten()
            .map(|bytes| SignedRecord::decode(bytes.as_slice()).map_err(storage_error))
            .transpose()
    }

    /// Returns the latest signed list naming this hash; legacy unsigned rows need a fresh keep.
    ///
    /// # Errors
    ///
    /// Returns an error if the database lock, authorization query or stored signed-record decoding fails.
    pub fn authorization(&self, owner: &str, hash: &[u8]) -> Result<Option<Authorization>> {
        self.authorization_at(owner, hash, crate::clock::Clock::system().timestamp())
    }

    /// [`Self::authorization`] at `now`.
    ///
    /// # Errors
    ///
    /// Returns an error if the database lock, authorization query or stored signed-record decoding fails.
    pub fn authorization_at(
        &self,
        owner: &str,
        hash: &[u8],
        now: i64,
    ) -> Result<Option<Authorization>> {
        let held: Option<(bool, Vec<u8>)> = lock(&self.db)?.query_row(
            "SELECT 1, `attachments`.`record` FROM `attachments` JOIN `blobs` ON `blobs`.`owner` = `attachments`.`slot`
             WHERE `attachments`.`owner` = ?1 AND `blobs`.`hash` = ?2 AND `attachments`.`expires` > ?3
             AND `attachments`.`record` IS NOT NULL
             UNION ALL
             SELECT 0, `owners`.`record` FROM `owners` JOIN `blobs` USING(`owner`)
             WHERE `owners`.`owner` = ?1 AND `blobs`.`hash` = ?2 AND `owners`.`record` IS NOT NULL LIMIT 1",
            params![owner, hash, now], |row| Ok((row.get(0)?, row.get(1)?)),
        ).optional().map_err(storage_error)?;
        held.map(|(attach, bytes)| {
            let record = SignedRecord::decode(bytes.as_slice()).map_err(storage_error)?;
            Ok(if attach {
                Authorization::Attach(record)
            } else {
                Authorization::Keep(record)
            })
        })
        .transpose()
    }

    /// Drops the attachments released by `secret` and refuses their release hash until they
    /// would have expired; false if there were none.
    ///
    /// # Errors
    ///
    /// Returns an error if database or removed-hash locking, the release transaction or orphan-file
    /// removal fails.
    pub fn release(&self, secret: &[u8]) -> Result<bool> {
        let release = dyapp_identity::sha256(secret);
        Ok(self.drop_attachments(
            "`release` = ?",
            "INSERT OR REPLACE INTO `released` SELECT `release`, MAX(`expires`) FROM `attachments`
             WHERE `release` = ?1 GROUP BY `release`",
            release.as_slice(),
        )? > 0)
    }

    /// Drops the attachments and release records expired at `now` (Unix seconds); returns how
    /// many attachments.
    ///
    /// # Errors
    ///
    /// Returns an error if `now` cannot fit storage, database or removed-hash locking fails,
    /// or expired-record deletion or orphan-file removal fails.
    pub fn expire(&self, now: u64) -> Result<usize> {
        self.drop_attachments(
            "`expires` <= ?",
            "DELETE FROM `released` WHERE `expires` <= ?1",
            i64::try_from(now).map_err(storage_error)?,
        )
    }

    /// Runs `first` with `param`, then drops the attachments matching `which`.
    fn drop_attachments(
        &self,
        which: &'static str,
        first: &'static str,
        param: impl rusqlite::ToSql,
    ) -> Result<usize> {
        let mut db = lock(&self.db)?;
        let tx = db.transaction().map_err(storage_error)?;
        tx.execute(first, [&param]).map_err(storage_error)?;
        // sql-format: which is a static clause chosen by internal callers.
        let mut query = tx
            .prepare(&format!("SELECT `slot` FROM `attachments` WHERE {which}"))
            .map_err(storage_error)?;
        let rows = query
            .query_map([&param], |row| row.get::<_, String>(0))
            .map_err(storage_error)?;
        let slots = collect_bounded(rows, MAX_RESULT_ROWS)?;
        drop(query);
        let orphans = Self::drop_lists(&tx, &slots, true)?;
        tx.commit().map_err(storage_error)?;
        self.remove(orphans)?;
        Ok(slots.len())
    }

    /// Drops inactive owners' keeps. Attachments retain their independent lifetime.
    ///
    /// # Errors
    ///
    /// Returns an error if database or removed-hash locking, expired-owner deletion or orphan-file
    /// removal fails.
    pub fn expire_owners(&self, cutoff: i64) -> Result<usize> {
        let mut db = lock(&self.db)?;
        let tx = db.transaction().map_err(storage_error)?;
        catchup::expire(&tx, cutoff)?;
        let mut query = tx
            .prepare("SELECT `owner` FROM `owners` WHERE `last_seen` <= ?")
            .map_err(storage_error)?;
        let rows = query
            .query_map([cutoff], |row| row.get::<_, String>(0))
            .map_err(storage_error)?;
        let owners = collect_bounded(rows, MAX_RESULT_ROWS)?;
        drop(query);
        let orphans = Self::drop_lists(&tx, &owners, false)?;
        tx.commit().map_err(storage_error)?;
        self.remove(orphans)?;
        Ok(owners.len())
    }

    fn drop_lists(tx: &Connection, owners: &[String], attachments: bool) -> Result<Vec<Vec<u8>>> {
        let mut dropped = Vec::new();
        for owner in owners {
            let hashes = hashes(tx, owner)?;
            dropped.extend(hashes);
            tx.execute("DELETE FROM `blobs` WHERE `owner` = ?", [owner])
                .map_err(storage_error)?;
            if attachments {
                tx.execute("DELETE FROM `attachments` WHERE `slot` = ?", [owner])
                    .map_err(storage_error)?;
            } else {
                catchup::discard(tx, owner)?;
                tx.execute("DELETE FROM `keep_history` WHERE `owner` = ?", [owner])
                    .map_err(storage_error)?;
                tx.execute("DELETE FROM `owners` WHERE `owner` = ?", [owner])
                    .map_err(storage_error)?;
            }
        }
        orphans(tx, dropped)
    }

    /// Evicts provisional proofs first, then assembled blobs by last read, attachments by
    /// creation time and keeps by liveness, down to `target` bytes.
    ///
    /// # Errors
    ///
    /// Returns an error if database or removed-hash locking, usage queries, eviction transactions
    /// or blob/cache-file removal fails.
    pub fn evict(&self, target: u64) -> Result<usize> {
        let mut db = lock(&self.db)?;
        let mut removed = catchup::evict(&mut db, target)?;
        removed = removed.saturating_add(self.evict_cache(&db, target)?);
        for (attachments, query) in [
            (
                true,
                "SELECT `slot` FROM `attachments` ORDER BY `created`, `slot` LIMIT 1",
            ),
            (
                false,
                "SELECT `owner` FROM `owners` ORDER BY `last_seen`, `owner` LIMIT 1",
            ),
        ] {
            // Bound work per request even when many lists hold the same blob.
            for _ in 0..4096 {
                if Self::used(&db)? <= target {
                    return Ok(removed);
                }
                let owner: Option<String> = db
                    .query_row(query, [], |row| row.get(0))
                    .optional()
                    .map_err(storage_error)?;
                let Some(owner) = owner else { break };
                let tx = db.transaction().map_err(storage_error)?;
                let orphans = Self::drop_lists(&tx, &[owner], attachments)?;
                tx.commit().map_err(storage_error)?;
                self.remove(orphans)?;
                removed = removed.saturating_add(1);
            }
            if attachments {
                let remain: bool = db
                    .query_row("SELECT EXISTS (SELECT 1 FROM `attachments`)", [], |row| {
                        row.get(0)
                    })
                    .map_err(storage_error)?;
                if remain {
                    return Ok(removed);
                }
            }
        }
        Ok(removed)
    }

    fn evict_cache(&self, db: &Connection, target: u64) -> Result<usize> {
        let mut removed = 0usize;
        while Self::used(db)? > target {
            let hash: Option<Vec<u8>> = db
                .query_row(
                    "SELECT `hash` FROM `cache` ORDER BY `read` LIMIT 1",
                    [],
                    |row| row.get(0),
                )
                .optional()
                .map_err(storage_error)?;
            let Some(hash) = hash else { break };
            remove_file(&self.cache.join(hex(&hash)))?;
            db.execute("DELETE FROM `cache` WHERE `hash` = ?", [&hash])
                .map_err(storage_error)?;
            removed = removed.saturating_add(1);
        }
        Ok(removed)
    }

    /// Removes a deny-listed blob's local payload while preserving keep and attachment rows.
    /// Returns whether stored content or storage metadata was present.
    ///
    /// # Errors
    ///
    /// Returns an error if the database lock, purge transaction or blob/cache-file removal fails.
    pub fn purge(&self, hash: &[u8]) -> Result<bool> {
        let mut db = lock(&self.db)?;
        let stored: bool = db
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM `blobs` WHERE `hash` = ?1 AND `size` IS NOT NULL) \
                 OR EXISTS (SELECT 1 FROM `manifests` WHERE `hash` = ?1) \
                 OR EXISTS (SELECT 1 FROM `shards` WHERE `hash` = ?1)",
                [hash],
                |row| row.get(0),
            )
            .map_err(storage_error)?;
        let file = remove_file(&self.path(hash))? | remove_file(&self.cache.join(hex(hash)))?;
        let tx = db.transaction().map_err(storage_error)?;
        tx.execute("DELETE FROM `cache` WHERE `hash` = ?", [hash])
            .map_err(storage_error)?;
        tx.execute("DELETE FROM `shards` WHERE `hash` = ?", [hash])
            .map_err(storage_error)?;
        tx.execute("DELETE FROM `manifests` WHERE `hash` = ?", [hash])
            .map_err(storage_error)?;
        tx.execute(
            "UPDATE `blobs` SET `size` = NULL, `cost` = NULL WHERE `hash` = ?",
            [hash],
        )
        .map_err(storage_error)?;
        if stored || file {
            tx.execute(
                "UPDATE `purges` SET `count` = `count` + 1 WHERE `id` = 1",
                [],
            )
            .map_err(storage_error)?;
        }
        tx.commit().map_err(storage_error)?;
        if stored || file {
            tracing::info!("deny-listed media purged");
        }
        Ok(stored || file)
    }

    fn remove(&self, hashes: Vec<Vec<u8>>) -> Result<()> {
        let mut removed = lock(&self.removed)?;
        for hash in hashes {
            remove_file(&self.path(&hash))?;
            if removed.len() < MAX_REMOVED {
                removed.push(hash);
            }
        }
        Ok(())
    }

    /// The hashes removed since the last call, so the node stops trusting what it knew of them.
    ///
    /// # Errors
    ///
    /// Returns an error if the removed-hash queue lock is poisoned.
    pub fn take_removed(&self) -> Result<Vec<Vec<u8>>> {
        Ok(std::mem::take(&mut *lock(&self.removed)?))
    }

    /// Stores `data` for `owner` if a keep or an attachment of the owner lists its hash and the
    /// owner stays within `quota` bytes. A repeated put is `Stored`.
    ///
    /// # Errors
    ///
    /// Returns an error if the database lock, quota queries, blob read/write or storage transaction
    /// fails. An unlisted blob or exceeded quota is reported through `Put`.
    pub fn put(&self, owner: &str, data: &[u8], quota: u64) -> Result<Put> {
        self.put_with(owner, data, quota, sync_directory)
    }

    fn put_with(
        &self,
        owner: &str,
        data: &[u8],
        quota: u64,
        sync: impl FnMut(&Path) -> Result<()>,
    ) -> Result<Put> {
        let hash = dyapp_identity::sha256(data);
        let mut db = lock(&self.db)?;
        let Some((stored, charge)) = whole_charge(&db, owner, &hash, data.len())? else {
            return Ok(Put::NotListed);
        };
        if charge > quota.saturating_mul(5) {
            return Ok(Put::OverQuota);
        }
        let held = self.get(&hash)?;
        if stored && held.as_deref() == Some(data) {
            return Ok(Put::Stored);
        }
        if held.as_deref() != Some(data) {
            write_aside_with(&self.path(&hash), data, sync)?;
        }
        let tx = db.transaction().map_err(storage_error)?;
        tx.execute(
            "UPDATE `blobs` SET `size` = ?1, `cost` = ?1 * 5 WHERE `hash` = ?2",
            params![sql_size(data.len())?, hash.as_slice()],
        )
        .map_err(storage_error)?;
        tx.execute("DELETE FROM `shards` WHERE `hash` = ?", [hash.as_slice()])
            .map_err(storage_error)?;
        tx.execute(
            "DELETE FROM `manifests` WHERE `hash` = ?",
            [hash.as_slice()],
        )
        .map_err(storage_error)?;
        tx.commit().map_err(storage_error)?;
        Ok(Put::Stored)
    }

    /// The stored manifest of a sharded blob.
    ///
    /// # Errors
    ///
    /// Returns an error if the database lock, manifest query or stored manifest decoding fails.
    pub fn manifest(&self, hash: &[u8]) -> Result<Option<proto::MediaManifest>> {
        let bytes: Option<Vec<u8>> = lock(&self.db)?
            .query_row(
                "SELECT `record` FROM `manifests` WHERE `hash` = ?",
                [hash],
                |r| r.get(0),
            )
            .optional()
            .map_err(storage_error)?;
        bytes
            .map(|b| proto::MediaManifest::decode(b.as_slice()).map_err(storage_error))
            .transpose()
    }

    /// Stores the manifest of a blob the owner lists, charging its billed bytes to `quota`.
    ///
    /// # Errors
    ///
    /// Returns an error if blob access, database locking or the manifest transaction fails,
    /// or the manifest has no valid billed size. Refusal statuses are reported through `Put`.
    pub fn put_manifest(
        &self,
        owner: &str,
        manifest: &proto::MediaManifest,
        quota: u64,
    ) -> Result<Put> {
        if let Some(data) = self.get(&manifest.hash)? {
            if dyapp_identity::sha256(&data).as_slice() == manifest.hash {
                return self.put(owner, &data, quota / 5);
            }
        }
        let mut db = lock(&self.db)?;
        let tx = db.transaction().map_err(storage_error)?;
        let previous: Option<Vec<u8>> = tx
            .query_row(
                "SELECT `record` FROM `manifests` WHERE `hash` = ?",
                [&manifest.hash],
                |r| r.get(0),
            )
            .optional()
            .map_err(storage_error)?;
        let bytes = manifest.encode_to_vec();
        if previous.as_ref().is_some_and(|old| *old != bytes) {
            return Ok(Put::Invalid);
        }
        // sql-format: OWNED is a constant fragment; owner and hash are bound.
        let (rows, held): (i64, Option<i64>) = tx.query_row(
            &format!("SELECT COUNT(*), MIN(COALESCE(`cost`, `size` * 5)) FROM `blobs` WHERE `hash` = ?2 AND {OWNED}"),
            params![owner, manifest.hash], |r| Ok((r.get(0)?, r.get(1)?))
        ).map_err(storage_error)?;
        if rows == 0 {
            return Ok(Put::NotListed);
        }
        let cost = manifest
            .billed_bytes()
            .ok_or_else(|| storage_error("invalid manifest"))?;
        let used = owner_usage(&tx, owner)?;
        let extra = cost
            .saturating_sub(held.map_or(0, i64::unsigned_abs))
            .saturating_mul(rows.unsigned_abs());
        if used.saturating_add(extra) > quota {
            return Ok(Put::OverQuota);
        }
        tx.execute(
            "INSERT OR IGNORE INTO `manifests` (`hash`, `record`) VALUES (?, ?)",
            params![manifest.hash, bytes],
        )
        .map_err(storage_error)?;
        tx.execute(
            "UPDATE `blobs` SET `size` = ?1, `cost` = ?2 WHERE `hash` = ?3",
            params![sql_size(manifest.length)?, sql_size(cost)?, manifest.hash],
        )
        .map_err(storage_error)?;
        tx.commit().map_err(storage_error)?;
        Ok(Put::Stored)
    }

    /// Stores shard `index` of a blob whose manifest is stored.
    ///
    /// # Errors
    ///
    /// Returns an error if blob access, database locking, manifest lookup or shard persistence fails.
    /// An invalid shard or missing manifest is reported through `Put`.
    pub fn put_shard(
        &self,
        manifest: &proto::MediaManifest,
        index: usize,
        data: &[u8],
    ) -> Result<Put> {
        if !manifest.accepts(index, data) {
            return Ok(Put::Invalid);
        }
        // A verified whole copy can generate the canonical shard without another stored object.
        if self
            .get(&manifest.hash)?
            .is_some_and(|d| dyapp_identity::sha256(&d).as_slice() == manifest.hash)
        {
            return Ok(Put::Stored);
        }
        let db = lock(&self.db)?;
        let held: Option<Vec<u8>> = db
            .query_row(
                "SELECT `record` FROM `manifests` WHERE `hash` = ?",
                [&manifest.hash],
                |r| r.get(0),
            )
            .optional()
            .map_err(storage_error)?;
        if held.as_deref() != Some(manifest.encode_to_vec().as_slice()) {
            return Ok(Put::NotListed);
        }
        db.execute(
            "INSERT INTO `shards` (`hash`, `idx`, `data`) VALUES (?, ?, ?)
             ON CONFLICT(`hash`, `idx`) DO UPDATE SET `data` = `excluded`.`data`",
            params![
                manifest.hash,
                i64::try_from(index).map_err(storage_error)?,
                data
            ],
        )
        .map_err(storage_error)?;
        Ok(Put::Stored)
    }

    /// Shard `index` of a blob: stored, or encoded from a verified whole copy.
    ///
    /// # Errors
    ///
    /// Returns an error if the database lock, shard query, whole-blob read or fallback erasure
    /// encoding fails.
    pub fn shard(&self, hash: &[u8], index: usize) -> Result<Option<Vec<u8>>> {
        let data: Option<Vec<u8>> = lock(&self.db)?
            .query_row(
                "SELECT `data` FROM `shards`
                 WHERE `hash` = ? AND `idx` = ? AND length(`data`) <= ?",
                params![
                    hash,
                    i64::try_from(index).map_err(storage_error)?,
                    sql_size(crate::replication::MEDIA_OBJECT_BYTES)?
                ],
                |r| r.get(0),
            )
            .optional()
            .map_err(storage_error)?;
        if data.is_some() {
            return Ok(data);
        }
        if let Some(whole) = self.get(hash)? {
            if dyapp_identity::sha256(&whole).as_slice() == hash && !whole.is_empty() {
                let (_, shards) = crate::replication::media_encode(&whole)?;
                return Ok(shards.get(index).cloned());
            }
        }
        Ok(None)
    }

    /// Invalid decoded content is discarded locally; ownership lists remain for reupload.
    ///
    /// # Errors
    ///
    /// Returns an error if the database lock or sharded-content removal transaction fails.
    pub fn discard_sharded(&self, hash: &[u8]) -> Result<()> {
        let mut db = lock(&self.db)?;
        let tx = db.transaction().map_err(storage_error)?;
        tx.execute("DELETE FROM `shards` WHERE `hash` = ?", [hash])
            .map_err(storage_error)?;
        tx.execute("DELETE FROM `manifests` WHERE `hash` = ?", [hash])
            .map_err(storage_error)?;
        tx.execute(
            "UPDATE `blobs` SET `size` = NULL, `cost` = NULL WHERE `hash` = ?",
            [hash],
        )
        .map_err(storage_error)?;
        tx.commit().map_err(storage_error)?;
        Ok(())
    }

    fn used(db: &Connection) -> Result<u64> {
        db.query_row(
            "SELECT COALESCE((SELECT SUM(`bytes`) FROM `keep_pending`), 0) + COALESCE((SELECT SUM(`history_bytes`) FROM `owners`), 0) + COALESCE((SELECT SUM(length(`record`)) FROM `manifests`), 0) + COALESCE((SELECT SUM(length(`data`)) FROM `shards`), 0) + COALESCE((SELECT SUM(`size`) FROM `cache`), 0) + COALESCE(SUM(`size`), 0) FROM \
             (SELECT MAX(`size`) AS `size` FROM `blobs` WHERE `size` IS NOT NULL AND `hash` NOT IN (SELECT `hash` FROM `manifests`) GROUP BY `hash`)",
            [],
            |row| row.get::<_, i64>(0),
        )
        .map(i64::unsigned_abs)
        .map_err(storage_error)
    }
}

#[cfg(test)]
mod tests;
