use super::{decode, lock, storage_error, BootstrapStore};
use crate::error::Result;
use dyapp_identity::SignedRecord;
use rusqlite::params;

/// Records, another-page flag, last sequence and whether the nonzero cursor expired.
pub type TopicPage = (Vec<SignedRecord>, bool, Option<i64>, bool);

impl BootstrapStore {
    /// Fetch unexpired group messages after this holder's sequence, without deleting them.
    ///
    /// # Errors
    /// Returns cursor-range, database-lock, query or stored-record decoding failures.
    pub fn fetch_topic_after(
        &self,
        topic: &[u8],
        after_seq: u64,
        limit: u32,
        max_bytes: u64,
        now: i64,
    ) -> Result<TopicPage> {
        let after = i64::try_from(after_seq)
            .map_err(|_| storage_error("group cursor is outside SQLite's range"))?;
        let db = lock(&self.messages)?;
        let mut query = db
            .prepare(
                "SELECT `record`, `seq` FROM `envelopes`
                 WHERE `mailbox` = ?1 AND `class` = 0 AND `expires_at` > ?2 AND `seq` > ?3
                 ORDER BY `seq` LIMIT ?4",
            )
            .map_err(storage_error)?;
        let rows: Vec<(Vec<u8>, i64)> = query
            .query_map(params![topic, now, after, limit.saturating_add(1)], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .and_then(Iterator::collect)
            .map_err(storage_error)?;
        let total = rows.len();
        let mut bytes = 0u64;
        let mut records = Vec::new();
        let mut next = None;
        for (row, seq) in rows.into_iter().take(limit as usize) {
            bytes = bytes.saturating_add(row.len() as u64);
            if bytes > max_bytes && !records.is_empty() {
                break;
            }
            records.push(decode(&row)?);
            next = Some(seq);
        }
        let expired = after > 0
            && !db
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM `envelopes`
                     WHERE `mailbox` = ?1 AND `class` = 0 AND `expires_at` > ?2)",
                    params![topic, now],
                    |row| row.get::<_, bool>(0),
                )
                .map_err(storage_error)?;
        let more = total > records.len();
        Ok((records, more, next, expired))
    }
}

#[cfg(test)]
mod tests {
    use super::{BootstrapStore, SignedRecord};

    fn record(id: u8) -> SignedRecord {
        SignedRecord {
            payload: vec![id; 32],
            ..SignedRecord::default()
        }
    }

    fn put(store: &BootstrapStore, topic: &[u8], id: u8, expires: i64, signal: bool) {
        store
            .put_plain(topic, &[id; 16], &record(id), signal, expires, u64::MAX)
            .unwrap();
    }

    #[test]
    fn topic_pages_preserve_sequence_and_do_not_delete_messages() {
        let dir = dyapp_test_support::test_dir().unwrap();
        let store = BootstrapStore::new(dir.path().to_str().unwrap()).unwrap();
        put(&store, &[1; 32], 1, 100, false);
        put(&store, &[1; 32], 2, 100, false);
        put(&store, &[2; 32], 3, 100, false);
        put(&store, &[1; 32], 4, 100, true);
        let first = store
            .fetch_topic_after(&[1; 32], 0, 1, u64::MAX, 20)
            .unwrap();
        assert_eq!(first.0.len(), 1);
        assert!(first.1);
        assert!(!first.3);
        let second = store
            .fetch_topic_after(
                &[1; 32],
                u64::try_from(first.2.unwrap()).unwrap(),
                10,
                u64::MAX,
                20,
            )
            .unwrap();
        assert_eq!(second.0.len(), 1);
        assert!(!second.1);
        assert!(!second.3);
        assert_ne!(first.0, second.0);
        assert_eq!(store.envelope_ids(&[1; 32], 10).unwrap().len(), 3);
    }

    #[test]
    fn an_empty_expired_topic_is_distinct_from_an_empty_initial_read() {
        let dir = dyapp_test_support::test_dir().unwrap();
        let store = BootstrapStore::new(dir.path().to_str().unwrap()).unwrap();
        put(&store, &[1; 32], 1, 10, false);
        let initial = store
            .fetch_topic_after(&[2; 32], 0, 10, u64::MAX, 20)
            .unwrap();
        assert_eq!(initial.0.len(), 0);
        assert!(!initial.3);
        let expired = store
            .fetch_topic_after(&[1; 32], 1, 10, u64::MAX, 20)
            .unwrap();
        assert_eq!(expired.0.len(), 0);
        assert!(expired.3);
        assert!(store
            .fetch_topic_after(&[1; 32], u64::MAX, 10, u64::MAX, 20)
            .is_err());
    }

    #[test]
    fn a_duplicate_put_does_not_duplicate_a_topic_page() {
        let dir = dyapp_test_support::test_dir().unwrap();
        let store = BootstrapStore::new(dir.path().to_str().unwrap()).unwrap();
        put(&store, &[1; 32], 1, 100, false);
        put(&store, &[1; 32], 1, 100, false);
        let page = store
            .fetch_topic_after(&[1; 32], 0, 10, u64::MAX, 20)
            .unwrap();
        assert_eq!(page.0.len(), 1);
    }
}
