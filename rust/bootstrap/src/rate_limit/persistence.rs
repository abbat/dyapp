use crate::clock::Clock;
use crate::storage::{lock, open, storage_error};
use crate::Result;
use hmac::{Hmac, Mac};
use rusqlite::{params, OptionalExtension};
use sha2::Sha256;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS `meta` (
         `name` TEXT PRIMARY KEY,
         `value` BLOB NOT NULL
     ) WITHOUT ROWID;
     CREATE TABLE IF NOT EXISTS `buckets` (
         `namespace` TEXT NOT NULL,
         `key` BLOB NOT NULL,
         `available` INTEGER NOT NULL,
         `refill_at` INTEGER NOT NULL,
         `expires_at` INTEGER NOT NULL,
         PRIMARY KEY (`namespace`, `key`)
     ) WITHOUT ROWID;
     CREATE INDEX IF NOT EXISTS `buckets_expiry` ON `buckets` (`expires_at`);
     CREATE TABLE IF NOT EXISTS `reputation` (
         `namespace` TEXT NOT NULL,
         `key` BLOB NOT NULL,
         `strikes` INTEGER NOT NULL,
         `last_at` INTEGER NOT NULL,
         `expires_at` INTEGER NOT NULL,
         PRIMARY KEY (`namespace`, `key`)
     ) WITHOUT ROWID;
     CREATE INDEX IF NOT EXISTS `reputation_expiry` ON `reputation` (`expires_at`);
     CREATE TABLE IF NOT EXISTS `traffic` (
         `namespace` TEXT PRIMARY KEY,
         `second` INTEGER NOT NULL,
         `bytes` INTEGER NOT NULL
     ) WITHOUT ROWID;";

#[derive(Clone)]
pub(super) struct BucketSnapshot {
    pub(super) available: u32,
    pub(super) refill_at: i64,
}

#[derive(Clone)]
pub(super) struct ReputationSnapshot {
    pub(super) strikes: u32,
    pub(super) last_at: i64,
}

#[derive(Clone)]
pub(super) struct Persistence {
    store: Arc<AbuseStore>,
    namespace: &'static str,
}

impl Persistence {
    pub(super) fn hash(&self, key: &str) -> Vec<u8> {
        self.store.hash(key).to_vec()
    }

    pub(super) fn load_buckets(
        &self,
        rate: u32,
        clock: &Clock,
    ) -> Result<Vec<(Vec<u8>, BucketSnapshot)>> {
        self.store.load_buckets(self.namespace, rate, clock)
    }

    pub(super) fn save_buckets(
        &self,
        buckets: &[(&[u8], BucketSnapshot)],
        clock: &Clock,
    ) -> Result<()> {
        self.store.save_buckets(self.namespace, buckets, clock)
    }

    pub(super) fn load_reputation(
        &self,
        clock: &Clock,
    ) -> Result<Vec<(Vec<u8>, ReputationSnapshot)>> {
        self.store.load_reputation(self.namespace, clock)
    }

    pub(super) fn save_reputation(
        &self,
        peers: &[(&[u8], ReputationSnapshot)],
        ban: Duration,
    ) -> Result<()> {
        self.store.save_reputation(self.namespace, peers, ban)
    }

    pub(super) fn load_traffic(&self, clock: &Clock) -> Result<Option<(u64, u64)>> {
        self.store.load_traffic(self.namespace, clock)
    }

    pub(super) fn save_traffic(&self, second: u64, bytes: u64) -> Result<()> {
        self.store.save_traffic(self.namespace, second, bytes)
    }
}

pub(crate) struct AbuseStore {
    db: Mutex<rusqlite::Connection>,
    hash_key: Hmac<Sha256>,
}

impl AbuseStore {
    pub(crate) fn open(dir: &Path) -> Result<Arc<Self>> {
        let db = open(&dir.join("abuse.db"), &[SCHEMA])?;
        let hash_key = {
            let db = lock(&db)?;
            let stored = db
                .query_row(
                    "SELECT `value` FROM `meta` WHERE `name` = 'bucket_hash'",
                    [],
                    |row| row.get::<_, Vec<u8>>(0),
                )
                .optional()
                .map_err(storage_error)?;
            if let Some(bytes) = stored {
                <[u8; 32]>::try_from(bytes)
                    .map_err(|_| storage_error("abuse.db has an invalid bucket hash key"))?
            } else {
                let key = crate::random()?;
                db.execute(
                    "INSERT INTO `meta` (`name`, `value`) VALUES ('bucket_hash', ?1)",
                    params![key.as_slice()],
                )
                .map_err(storage_error)?;
                key
            }
        };
        let hash_key = <Hmac<Sha256> as Mac>::new_from_slice(&hash_key)
            .map_err(|_| storage_error("abuse.db has an invalid bucket hash key"))?;
        Ok(Arc::new(Self { db, hash_key }))
    }

    pub(super) fn persistent(self: &Arc<Self>, namespace: &'static str) -> Persistence {
        Persistence {
            store: self.clone(),
            namespace,
        }
    }

    fn hash(&self, key: &str) -> [u8; 32] {
        let mut mac = self.hash_key.clone();
        mac.update(key.as_bytes());
        mac.finalize().into_bytes().into()
    }

    fn load_buckets(
        &self,
        namespace: &str,
        rate: u32,
        clock: &Clock,
    ) -> Result<Vec<(Vec<u8>, BucketSnapshot)>> {
        let db = lock(&self.db)?;
        let mut query = db
            .prepare(
                "SELECT `key`, `available`, `refill_at` FROM `buckets`
                 WHERE `namespace` = ?1 AND `expires_at` > ?2
                 ORDER BY `expires_at` DESC LIMIT 10000",
            )
            .map_err(storage_error)?;
        let now = unix_nanos(clock);
        let rows = query
            .query_map(params![namespace, now], |row| {
                Ok((
                    row.get::<_, Vec<u8>>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            })
            .map_err(storage_error)?
            .filter_map(|row| match row {
                Ok((key, available, refill_at)) if key.len() == 32 => {
                    let available = u32::try_from(available).unwrap_or(0);
                    let available = if available < rate { available } else { 0 };
                    Some(Ok((
                        key,
                        BucketSnapshot {
                            available,
                            refill_at,
                        },
                    )))
                }
                Ok(_) => None,
                Err(error) => Some(Err(storage_error(error))),
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(rows)
    }

    fn save_buckets(
        &self,
        namespace: &str,
        buckets: &[(&[u8], BucketSnapshot)],
        clock: &Clock,
    ) -> Result<()> {
        let mut db = lock(&self.db)?;
        let transaction = db.transaction().map_err(storage_error)?;
        transaction
            .execute(
                "DELETE FROM `buckets` WHERE `namespace` = ?1",
                params![namespace],
            )
            .map_err(storage_error)?;
        for (key, bucket) in buckets {
            transaction
                .execute(
                    "INSERT INTO `buckets`
                     (`namespace`, `key`, `available`, `refill_at`, `expires_at`)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        namespace,
                        key,
                        i64::from(bucket.available),
                        bucket.refill_at,
                        unix_nanos(clock).saturating_add(1_000_000_000)
                    ],
                )
                .map_err(storage_error)?;
        }
        transaction.commit().map_err(storage_error)
    }

    fn load_reputation(
        &self,
        namespace: &str,
        clock: &Clock,
    ) -> Result<Vec<(Vec<u8>, ReputationSnapshot)>> {
        let db = lock(&self.db)?;
        let mut query = db
            .prepare(
                "SELECT `key`, `strikes`, `last_at` FROM `reputation`
                 WHERE `namespace` = ?1 AND `expires_at` > ?2
                 ORDER BY `expires_at` DESC LIMIT 10000",
            )
            .map_err(storage_error)?;
        let rows = query
            .query_map(params![namespace, unix_nanos(clock)], |row| {
                Ok((
                    row.get::<_, Vec<u8>>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            })
            .map_err(storage_error)?
            .filter_map(|row| match row {
                Ok((key, strikes, last_at)) if key.len() == 32 => {
                    let strikes = if strikes > 0 {
                        u32::try_from(strikes).unwrap_or(u32::MAX)
                    } else {
                        u32::MAX
                    };
                    Some(Ok((key, ReputationSnapshot { strikes, last_at })))
                }
                Ok(_) => None,
                Err(error) => Some(Err(storage_error(error))),
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(rows)
    }

    fn save_reputation(
        &self,
        namespace: &str,
        peers: &[(&[u8], ReputationSnapshot)],
        ban: Duration,
    ) -> Result<()> {
        let mut db = lock(&self.db)?;
        let transaction = db.transaction().map_err(storage_error)?;
        transaction
            .execute(
                "DELETE FROM `reputation` WHERE `namespace` = ?1",
                params![namespace],
            )
            .map_err(storage_error)?;
        for (key, peer) in peers {
            transaction
                .execute(
                    "INSERT INTO `reputation`
                     (`namespace`, `key`, `strikes`, `last_at`, `expires_at`)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        namespace,
                        key,
                        i64::from(peer.strikes),
                        peer.last_at,
                        peer.last_at
                            .saturating_add(i64::try_from(ban.as_nanos()).unwrap_or(i64::MAX))
                    ],
                )
                .map_err(storage_error)?;
        }
        transaction.commit().map_err(storage_error)
    }

    fn load_traffic(&self, namespace: &str, clock: &Clock) -> Result<Option<(u64, u64)>> {
        let db = lock(&self.db)?;
        let row = db
            .query_row(
                "SELECT `second`, `bytes` FROM `traffic` WHERE `namespace` = ?1",
                params![namespace],
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
            )
            .optional()
            .map_err(storage_error)?;
        Ok(row.and_then(|(second, bytes)| {
            let second = u64::try_from(second).ok()?;
            if second != clock.unix_secs() {
                return None;
            }
            let bytes = u64::try_from(bytes).unwrap_or(u64::MAX);
            Some((second, bytes))
        }))
    }

    fn save_traffic(&self, namespace: &str, second: u64, bytes: u64) -> Result<()> {
        lock(&self.db)?
            .execute(
                "INSERT INTO `traffic` (`namespace`, `second`, `bytes`) VALUES (?1, ?2, ?3)
                 ON CONFLICT (`namespace`) DO UPDATE SET `second` = `excluded`.`second`,
                 `bytes` = `excluded`.`bytes`",
                params![
                    namespace,
                    i64::try_from(second).unwrap_or(i64::MAX),
                    i64::try_from(bytes).unwrap_or(i64::MAX)
                ],
            )
            .map_err(storage_error)?;
        Ok(())
    }
}

fn unix_nanos(clock: &Clock) -> i64 {
    i64::try_from(clock.unix().as_nanos()).unwrap_or(i64::MAX)
}

pub(super) fn wall_time(clock: &Clock, instant: std::time::Instant) -> i64 {
    let now = clock.instant();
    let elapsed = now.saturating_duration_since(instant);
    let remaining = instant.saturating_duration_since(now);
    if remaining > Duration::ZERO {
        unix_nanos(clock).saturating_add(i64::try_from(remaining.as_nanos()).unwrap_or(i64::MAX))
    } else {
        unix_nanos(clock).saturating_sub(i64::try_from(elapsed.as_nanos()).unwrap_or(i64::MAX))
    }
}
