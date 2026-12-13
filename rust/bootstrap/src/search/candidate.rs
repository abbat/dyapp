//! Builds the next index generation beside the serving file, in bounded background batches.

use super::{
    flip, generation_file, insert_profile, params, rand_bytes, select_keys, stamp, storage,
    storage_error, uncount, Connection, Message, OptionalExtension, Overflow, Path, PathBuf,
    Profile, Result, SearchIndex, SignedRecord, SCHEMA,
};
use crate::maintenance::RebuildBudget;
use rusqlite::types::Value;

/// Keys per copy or replay batch.
const COPY_KEYS: u32 = 256;
/// Changed keys a final unlocked round may take; activation replays the rest under the lock.
pub(super) const SETTLED_KEYS: usize = 1024;
/// Unlocked replay rounds before the build is postponed.
const REPLAY_ROUNDS: u32 = 8;
/// The `key` row, copied as it is: version, tombstone, limits, heartbeat, newcomer bookkeeping.
const KEY_COLUMNS: &str = "`key`, `topic`, `version`, `deleted`, `updated`, `heartbeat`, \
    `beat_day`, `beats`, `first_seen`, `bytes`";
/// Estimated bytes of a key row and its index entries, for the I/O budget.
const KEY_ROW_BYTES: u64 = 128;

/// A generation file built beside the active one and not yet active.
#[derive(Debug)]
pub struct Candidate {
    /// The generation file, `profiles-idx-v{version}.db`.
    pub path: PathBuf,
    /// The index format version it is built for.
    pub version: u32,
}

/// Why a build stopped. All but `Postpone` stop tracking and delete the candidate; the node
/// retries after an hour.
#[derive(Debug)]
pub enum Abort {
    /// More keys changed than tracking holds.
    Overflow,
    /// Free space is below `min_free_mb`.
    Disk,
    /// A store error.
    Io(crate::error::BootstrapError),
    /// Replay did not settle within its rounds; the candidate and tracking stay for `replay`
    /// in 10 minutes.
    Postpone(Candidate),
}

impl From<crate::error::BootstrapError> for Abort {
    fn from(error: crate::error::BootstrapError) -> Self {
        Self::Io(error)
    }
}

/// The source state of one key.
pub(super) struct Row {
    columns: Vec<Value>,
    version: i64,
    record: Option<Vec<u8>>,
    r: Option<i64>,
}

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

fn file_len(path: &Path) -> u64 {
    std::fs::metadata(path).map_or(0, |meta| meta.len())
}

/// Deletes a database file with its `-wal` and `-shm`; a leftover is deleted at the next start.
pub(super) fn remove_files(path: &Path) {
    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(sibling(path, suffix));
    }
}

fn free(path: &Path) -> Result<u64> {
    let dir = path.parent().unwrap_or(Path::new("."));
    storage::free(&dir.to_string_lossy())
}

/// Reads the state of `keys` from the source in one read transaction; `None` for an absent key.
pub(super) fn read(db: &Connection, keys: &[[u8; 32]]) -> Result<Vec<([u8; 32], Option<Row>)>> {
    let tx = db.unchecked_transaction().map_err(storage_error)?;
    let mut out = Vec::with_capacity(keys.len());
    for key in keys {
        // sql-format: KEY_COLUMNS is an in-code constant identifier list.
        let columns: Option<Vec<Value>> = tx
            .prepare_cached(&format!("SELECT {KEY_COLUMNS} FROM `key` WHERE `key` = ?"))
            .map_err(storage_error)?
            .query_row([&key[..]], |row| {
                (0..row.as_ref().column_count())
                    .map(|i| row.get(i))
                    .collect()
            })
            .optional()
            .map_err(storage_error)?;
        let Some(columns) = columns else {
            out.push((*key, None));
            continue;
        };
        let one = |sql: &'static str| -> Result<Option<Value>> {
            tx.prepare_cached(sql)
                .map_err(storage_error)?
                .query_row([&key[..]], |row| row.get(0))
                .optional()
                .map_err(storage_error)
        };
        let record = match one("SELECT `record` FROM `record` WHERE `key` = ?")? {
            Some(Value::Blob(record)) => Some(record),
            _ => None,
        };
        let r = match one("SELECT `r` FROM `profile` WHERE `key` = ?")? {
            Some(Value::Integer(r)) => Some(r),
            _ => None,
        };
        let Some(&Value::Integer(version)) = columns.get(2) else {
            return Err(storage_error("invalid search key version"));
        };
        out.push((
            *key,
            Some(Row {
                columns,
                version,
                record,
                r,
            }),
        ));
    }
    Ok(out)
}

/// `apply_rows` in a transaction of its own.
fn apply(db: &mut Connection, rows: &[([u8; 32], Option<Row>)]) -> Result<u64> {
    let tx = db.transaction().map_err(storage_error)?;
    let bytes = apply_rows(&tx, rows)?;
    tx.commit().map_err(storage_error)?;
    Ok(bytes)
}

/// Makes the candidate hold the source state of each key: the old rows go with their digest
/// and place counts, the source rows come in, the derived tables rebuilt from the record.
/// Idempotent. Returns the estimated bytes written.
pub(super) fn apply_rows(tx: &Connection, rows: &[([u8; 32], Option<Row>)]) -> Result<u64> {
    let mut bytes: u64 = 0;
    for (key, row) in rows {
        let old: Option<i64> = tx
            .query_row(
                "SELECT `version` FROM `key` WHERE `key` = ?",
                [&key[..]],
                |row| row.get(0),
            )
            .optional()
            .map_err(storage_error)?;
        if let Some(version) = old {
            flip(tx, key, version.unsigned_abs())?;
            uncount(tx, &key[..])?;
            for table in ["profile", "interest", "seeking_gender", "record", "key"] {
                // sql-format: table comes from the literal array above.
                tx.execute(
                    &format!("DELETE FROM `{table}` WHERE `key` = ?"),
                    [&key[..]],
                )
                .map_err(storage_error)?;
            }
        }
        bytes = bytes.saturating_add(KEY_ROW_BYTES);
        let Some(row) = row else {
            continue;
        };
        // sql-format: KEY_COLUMNS is a constant; every row value is bound.
        tx.execute(
            &format!("INSERT INTO `key` ({KEY_COLUMNS}) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"),
            rusqlite::params_from_iter(&row.columns),
        )
        .map_err(storage_error)?;
        flip(tx, key, row.version.unsigned_abs())?;
        if let Some(record) = &row.record {
            let profile = SignedRecord::decode(record.as_slice())
                .ok()
                .and_then(|signed| Profile::decode(signed.payload.as_slice()).ok())
                .ok_or_else(|| storage_error("invalid indexed record"))?;
            if !profile.deleted {
                let r = match row.r {
                    Some(r) => r,
                    None => i64::from_ne_bytes(rand_bytes()?),
                };
                insert_profile(tx, key, &profile, r)?;
            }
            super::insert_record(tx, key, record)?;
            bytes = bytes.saturating_add(record.len() as u64);
        }
    }
    Ok(bytes)
}

fn keys(rows: Vec<Vec<u8>>) -> Result<Vec<[u8; 32]>> {
    rows.into_iter()
        .map(|key| {
            key.try_into()
                .map_err(|_| storage_error("invalid search key length"))
        })
        .collect()
}

impl SearchIndex {
    /// The file of generation `version` (2 and up) beside this one: `profiles-idx-v2.db`.
    pub(crate) fn generation_path(&self, version: u32) -> PathBuf {
        generation_file(&self.path, version)
    }

    /// Copies the index into a new generation file, then replays the keys changed meanwhile
    /// until a round takes at most 1024. The old generation serves throughout; `min_free`
    /// bytes stay free on its disk.
    // shortcut: batches run inline; use a dedicated task if rebuilds block the caller.
    ///
    /// # Errors
    ///
    /// Returns `Disk` if the reserved free space cannot be maintained, `Overflow` if dirty tracking
    /// overflows, `Postpone` if replay does not settle, or a storage abort if copying/replay fails.
    pub async fn build(
        &self,
        version: u32,
        budget: &RebuildBudget,
        min_free: u64,
    ) -> std::result::Result<Candidate, Abort> {
        let candidate = Candidate {
            path: self.generation_path(version),
            version,
        };
        match self.copy(&candidate, budget, min_free).await {
            Ok(()) => self.replay(candidate, budget, min_free).await,
            Err(abort) => {
                self.discard(&candidate.path);
                Err(abort)
            }
        }
    }

    /// Replays changed keys into a built or postponed candidate.
    ///
    /// # Errors
    ///
    /// Returns `Disk` if the free-space reserve is exhausted, `Overflow` if dirty tracking overflows,
    /// `Postpone` if replay does not settle, or a storage abort if replay fails.
    pub async fn replay(
        &self,
        candidate: Candidate,
        budget: &RebuildBudget,
        min_free: u64,
    ) -> std::result::Result<Candidate, Abort> {
        match self.rounds(&candidate, budget, min_free).await {
            Ok(true) => Ok(candidate),
            Ok(false) => Err(Abort::Postpone(candidate)),
            Err(abort) => {
                self.discard(&candidate.path);
                Err(abort)
            }
        }
    }

    pub(super) fn discard(&self, path: &Path) {
        let _ = self.track_stop();
        remove_files(path);
    }

    async fn copy(
        &self,
        candidate: &Candidate,
        budget: &RebuildBudget,
        min_free: u64,
    ) -> std::result::Result<(), Abort> {
        let active = self.active_path();
        let need = file_len(&active)
            .saturating_add(file_len(&sibling(&active, "-wal")))
            .saturating_add(min_free);
        if free(&self.path)? < need {
            return Err(Abort::Disk);
        }
        // A candidate of an earlier attempt is stale: tracking restarts below.
        remove_files(&candidate.path);
        self.track_start()?;
        let mut db = storage::open(&candidate.path, &[SCHEMA])?
            .into_inner()
            .map_err(storage_error)?;
        stamp(&db, candidate.version, false)?;
        db.execute(
            "UPDATE `meta` SET `value` = ? WHERE `name` = 'created'",
            [self.created()],
        )
        .map_err(storage_error)?;
        let file = candidate.path.to_string_lossy();
        let mut after = Vec::new();
        loop {
            let batch = keys(select_keys(
                &*self.reader()?,
                "SELECT `key` FROM `key` WHERE `key` > ? ORDER BY `key` LIMIT ?",
                params![after, COPY_KEYS],
            )?)?;
            let Some(last) = batch.last() else {
                return Ok(());
            };
            let rows = read(&*self.reader()?, &batch)?;
            let bytes = apply(&mut db, &rows)?;
            let percent = u32::from(last[0]) * 100 / 256;
            after = last.to_vec();
            self.pace(
                budget,
                bytes,
                &file,
                u8::try_from(percent).map_err(storage_error)?,
                min_free,
            )
            .await?;
        }
    }

    /// Unlocked replay rounds; true once a round took at most `SETTLED_KEYS` keys.
    async fn rounds(
        &self,
        candidate: &Candidate,
        budget: &RebuildBudget,
        min_free: u64,
    ) -> std::result::Result<bool, Abort> {
        let mut db = Connection::open(&candidate.path).map_err(storage_error)?;
        storage::bound_values(&db).map_err(storage_error)?;
        let file = candidate.path.to_string_lossy();
        for _ in 0..REPLAY_ROUNDS {
            let changed = self.take_dirty()?.map_err(|Overflow| Abort::Overflow)?;
            for batch in changed.chunks(COPY_KEYS as usize) {
                let rows = read(&*self.reader()?, batch)?;
                let bytes = apply(&mut db, &rows)?;
                self.pace(budget, bytes, &file, 99, min_free).await?;
            }
            if changed.len() <= SETTLED_KEYS {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Waits for the I/O budget after a batch, then checks the free space.
    async fn pace(
        &self,
        budget: &RebuildBudget,
        bytes: u64,
        file: &str,
        percent: u8,
        min_free: u64,
    ) -> std::result::Result<(), Abort> {
        budget.after_batch(bytes, file, percent).await;
        if free(&self.path)? < min_free {
            return Err(Abort::Disk);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{file_len, sibling};

    #[test]
    fn generation_space_accounts_for_existing_files_and_an_absent_wal() {
        let dir = dyapp_test_support::test_dir().unwrap();
        let db = dir.path().join("profiles-idx.db");
        let wal = sibling(&db, "-wal");
        std::fs::write(&db, b"generation").unwrap();
        assert_eq!(file_len(&db), 10);
        assert_eq!(file_len(&wal), 0);

        std::fs::write(&wal, b"pending rows").unwrap();
        assert_eq!(file_len(&wal), 12);
    }
}
