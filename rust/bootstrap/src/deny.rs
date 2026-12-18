//! The operator's deny list in `<storage.dir>/deny.db`, edited by `dyappd deny` while the node
//! runs. An entry is a libp2p peer ID, an IP group as the node computes it (`203.0.113.0/24`) or
//! the lowercase hex SHA-256 of an identity or device key or of a media blob.

use crate::config::Limits;
use crate::error::Result;
use crate::node::ip_group;
use crate::storage::{collect_bounded, lock, open, storage_error, MAX_RESULT_ROWS};
use dyapp_identity::{Domain, Identity, SignedRecord};
use dyapp_p2p_net::proto;
use libp2p::identity::{ed25519, PublicKey};
use libp2p::PeerId;
use prost::Message;
use rusqlite::{params, Connection};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;

/// The deny list database, shared by the node and the `dyappd deny` command.
pub struct DenyStore {
    db: Mutex<Connection>,
}

/// The entry in its stored form, or `None` when it is no peer ID, SHA-256 or IP group with the
/// prefix of `limits` (an address in the group is masked: `203.0.113.77/24` is `203.0.113.0/24`).
#[must_use]
pub fn normalize(entry: &str, limits: &Limits) -> Option<String> {
    let entry = entry.trim();
    if entry.parse::<PeerId>().is_ok() {
        return Some(entry.to_string());
    }
    let hash = entry.to_ascii_lowercase();
    if hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Some(hash);
    }
    let (ip, prefix) = entry.split_once('/')?;
    let ip: std::net::IpAddr = ip.parse().ok()?;
    let want = if ip.is_ipv4() {
        limits.ipv4_prefix
    } else {
        limits.ipv6_prefix
    };
    (prefix.parse() == Ok(want)).then(|| ip_group(&ip.into(), limits))
}

/// Most entries a shared list carries, so that it fits one 2 MiB message.
pub const MAX_SHARED: usize = 20_000;

/// Lists of at most this many other nodes are kept, the most recently received ones.
pub const MAX_RECEIVED: u32 = 1000;

/// The node's own list as it shares it: sorted entries, cut at [`MAX_SHARED`], signed by `key`.
pub fn sign<S: std::hash::BuildHasher>(
    key: &Identity,
    entries: &HashSet<String, S>,
) -> SignedRecord {
    sign_at(
        key,
        entries,
        crate::clock::Clock::system().timestamp().unsigned_abs(),
    )
}

/// [`sign`] at `now`.
#[must_use]
pub fn sign_at<S: std::hash::BuildHasher>(
    key: &Identity,
    entries: &HashSet<String, S>,
    now: u64,
) -> SignedRecord {
    let mut entries: Vec<String> = entries.iter().cloned().collect();
    entries.sort();
    if entries.len() > MAX_SHARED {
        tracing::warn!(entries = entries.len(), MAX_SHARED, "shared deny list cut");
        entries.truncate(MAX_SHARED);
    }
    let list = proto::DenyList { time: now, entries };
    key.sign(Domain::DenyList, list.encode_to_vec())
}

/// The list in `record` when `peer`'s own node key signed it.
#[must_use]
pub fn verify(record: &SignedRecord, peer: &PeerId) -> Option<proto::DenyList> {
    record.verify(Domain::DenyList).ok()?;
    let key = ed25519::PublicKey::try_from_bytes(&record.public_key).ok()?;
    if PublicKey::from(key).to_peer_id() != *peer {
        return None;
    }
    proto::DenyList::decode(record.payload.as_slice()).ok()
}

/// The signing key of `keypair` (an Ed25519 libp2p key) for [`sign`].
#[must_use]
pub fn signer(keypair: &libp2p::identity::Keypair) -> Option<Identity> {
    let secret = keypair.clone().try_into_ed25519().ok()?.secret();
    Some(Identity::from_secret(secret.as_ref().try_into().ok()?))
}

impl DenyStore {
    /// Opens or creates the database at `path`.
    ///
    /// # Errors
    ///
    /// Returns an error if the database cannot be opened, has an unsupported format,
    /// or its schema and SQLite settings cannot be initialized.
    pub fn open(path: &Path) -> Result<Self> {
        Ok(Self {
            db: open(
                path,
                &["CREATE TABLE IF NOT EXISTS `deny` (
                     `entry` TEXT PRIMARY KEY,
                     `note` TEXT NOT NULL,
                     `added` INTEGER NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS `received` (
                     `peer` TEXT PRIMARY KEY,
                     `time` INTEGER NOT NULL,
                     `record` BLOB NOT NULL,
                     `received` INTEGER NOT NULL
                 );"],
            )?,
        })
    }

    /// Stores `peer`'s signed list, checked by [`verify`], unless one signed at `time` or later is
    /// stored; false then. The node takes no action on it.
    ///
    /// # Errors
    ///
    /// Returns an error if database locking, storing the newer list or pruning older lists fails.
    pub fn keep_received(&self, peer: &str, time: u64, record: &SignedRecord) -> Result<bool> {
        self.keep_received_at(
            peer,
            time,
            record,
            crate::clock::Clock::system().timestamp(),
        )
    }

    /// [`Self::keep_received`] at `now`.
    ///
    /// # Errors
    ///
    /// Returns an error if database locking, storing the newer list or pruning older lists fails.
    pub fn keep_received_at(
        &self,
        peer: &str,
        time: u64,
        record: &SignedRecord,
        now: i64,
    ) -> Result<bool> {
        let db = lock(&self.db)?;
        let kept = db
            .execute(
                "INSERT INTO `received` (`peer`, `time`, `record`, `received`) VALUES (?, ?, ?, ?)
                 ON CONFLICT (`peer`) DO UPDATE SET `time` = `excluded`.`time`,
                     `record` = `excluded`.`record`, `received` = `excluded`.`received`
                 WHERE `excluded`.`time` > `received`.`time`",
                params![
                    peer,
                    i64::try_from(time).unwrap_or(i64::MAX),
                    record.encode_to_vec(),
                    now
                ],
            )
            .map_err(storage_error)?;
        db.execute(
            "DELETE FROM `received` WHERE `peer` NOT IN
                 (SELECT `peer` FROM `received` ORDER BY `received` DESC, `peer` LIMIT ?)",
            [MAX_RECEIVED],
        )
        .map_err(storage_error)?;
        Ok(kept > 0)
    }

    /// Every stored list: the node that signed it, the signing time and the signed record.
    ///
    /// # Errors
    ///
    /// Returns an error if database locking, reading stored lists or signed-record decoding fails.
    pub fn received(&self) -> Result<Vec<(String, i64, SignedRecord)>> {
        let db = lock(&self.db)?;
        let mut statement = db
            .prepare("SELECT `peer`, `time`, `record` FROM `received` ORDER BY `peer`")
            .map_err(storage_error)?;
        let rows = statement
            .query_map([], |row| {
                let record: Vec<u8> = row.get(2)?;
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?, record))
            })
            .map_err(storage_error)?;
        collect_bounded(rows, usize::try_from(MAX_RECEIVED).unwrap_or(usize::MAX))?
            .into_iter()
            .map(|(peer, time, record)| {
                let record = SignedRecord::decode(record.as_slice()).map_err(storage_error)?;
                Ok((peer, time, record))
            })
            .collect()
    }

    /// Adds an entry; false when it was listed already.
    ///
    /// # Errors
    ///
    /// Returns an error if database locking or inserting the deny entry fails.
    pub fn add(&self, entry: &str, note: &str) -> Result<bool> {
        let added = lock(&self.db)?
            .execute(
                "INSERT OR IGNORE INTO `deny` (`entry`, `note`, `added`) VALUES (?, ?, ?)",
                params![entry, note, crate::clock::Clock::system().timestamp()],
            )
            .map_err(storage_error)?;
        Ok(added > 0)
    }

    /// Removes an entry; false when it was not listed.
    ///
    /// # Errors
    ///
    /// Returns an error if database locking or deleting the deny entry fails.
    pub fn remove(&self, entry: &str) -> Result<bool> {
        let removed = lock(&self.db)?
            .execute("DELETE FROM `deny` WHERE `entry` = ?", [entry])
            .map_err(storage_error)?;
        Ok(removed > 0)
    }

    /// Every entry with its note and the Unix time it was added, oldest first.
    ///
    /// # Errors
    ///
    /// Returns an error if database locking or reading deny entries and their metadata fails.
    pub fn list(&self) -> Result<Vec<(String, String, i64)>> {
        let db = lock(&self.db)?;
        let mut statement = db
            .prepare("SELECT `entry`, `note`, `added` FROM `deny` ORDER BY `added`, `entry`")
            .map_err(storage_error)?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            })
            .map_err(storage_error)?;
        collect_bounded(rows, MAX_RESULT_ROWS)
    }

    // shortcut: the node holds every entry in memory; query the indexed table per request if
    // lists grow past a few hundred thousand entries.
    /// Every entry, without notes.
    ///
    /// # Errors
    ///
    /// Returns an error if database locking or reading the deny entries fails.
    pub fn entries(&self) -> Result<HashSet<String>> {
        Ok(self.list()?.into_iter().map(|(entry, ..)| entry).collect())
    }

    /// A counter that changes when another connection commits, so the node reloads only then.
    ///
    /// # Errors
    ///
    /// Returns an error if database locking or reading SQLite's data-version counter fails.
    pub fn version(&self) -> Result<i64> {
        lock(&self.db)?
            .query_row("PRAGMA data_version", [], |row| row.get(0))
            .map_err(storage_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deny_store_adds_lists_and_removes() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let dir = test_dir
            .path()
            .join(format!("dyapp-deny-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = DenyStore::open(&dir.join("deny.db")).unwrap();
        let peer = PeerId::random().to_string();
        let hash = "ab".repeat(32);
        assert!(store.add(&peer, "spam").unwrap());
        assert!(store.add("203.0.113.0/24", "").unwrap());
        assert!(store.add(&hash, "").unwrap());
        let limits = Limits::default();
        let entries = store.entries().unwrap();
        assert!(entries.contains(&peer) && entries.contains("203.0.113.0/24"));
        assert!(entries.contains(&hash.to_lowercase()));
        assert!(store
            .list()
            .unwrap()
            .iter()
            .any(|(e, n, _)| *e == peer && n == "spam"));
        assert!(!store.add("203.0.113.0/24", "").unwrap());
        assert!(store.remove("203.0.113.0/24").unwrap());
        assert!(!store.remove("203.0.113.0/24").unwrap());
        let n = |entry| normalize(entry, &limits);
        assert_eq!(n("2001:db8:1:5::/48").as_deref(), Some("2001:db8:1::/48"));
        assert_eq!(n("203.0.113.77/24").as_deref(), Some("203.0.113.0/24"));
        assert_eq!(n("203.0.113.0/16"), None);
        assert_eq!(n("bogus"), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn corrupt_received_rows_stop_at_the_retained_list_boundary() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let dir = test_dir
            .path()
            .join(format!("dyapp-deny-limit-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = DenyStore::open(&dir.join("deny.db")).unwrap();
        let db = lock(&store.db).unwrap();
        let tx = db.unchecked_transaction().unwrap();
        for peer in 0..MAX_RECEIVED {
            tx.execute(
                "INSERT INTO `received` VALUES (?, 1, x'', 1)",
                [peer.to_string()],
            )
            .unwrap();
        }
        tx.commit().unwrap();
        drop(db);
        assert_eq!(
            store.received().unwrap().len(),
            usize::try_from(MAX_RECEIVED).unwrap()
        );
        lock(&store.db)
            .unwrap()
            .execute("INSERT INTO `received` VALUES ('over', 1, x'', 1)", [])
            .unwrap();
        assert!(store.received().is_err());
    }

    #[test]
    fn released_deny_store_preserves_local_and_signed_received_lists() {
        let dir = dyapp_test_support::test_dir().unwrap();
        let path = dir.path().join("deny.db");
        let key = Identity::from_secret(&[7; 32]);
        let entry = "203.0.113.0/24";
        let record = sign_at(&key, &[entry.into()].into(), 42);
        let public = ed25519::PublicKey::try_from_bytes(&record.public_key).unwrap();
        let peer = PublicKey::from(public).to_peer_id();

        let db = Connection::open(&path).unwrap();
        // DDL from the v0.0.1 tag (83d448678).
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS `deny` (
                 `entry` TEXT PRIMARY KEY,
                 `note` TEXT NOT NULL,
                 `added` INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS `received` (
                 `peer` TEXT PRIMARY KEY,
                 `time` INTEGER NOT NULL,
                 `record` BLOB NOT NULL,
                 `received` INTEGER NOT NULL
             );",
        )
        .unwrap();
        db.execute(
            "INSERT INTO `deny` (`entry`, `note`, `added`) VALUES (?, ?, ?)",
            params![entry, "fixture", 41],
        )
        .unwrap();
        db.execute(
            "INSERT INTO `received` (`peer`, `time`, `record`, `received`)
             VALUES (?, ?, ?, ?)",
            params![peer.to_string(), 42, record.encode_to_vec(), 43],
        )
        .unwrap();
        drop(db);

        let store = DenyStore::open(&path).unwrap();
        assert_eq!(
            store.list().unwrap(),
            [(entry.into(), "fixture".into(), 41)]
        );
        let received = store.received().unwrap();
        assert_eq!(received, [(peer.to_string(), 42, record)]);
        assert_eq!(verify(&received[0].2, &peer).unwrap().entries, [entry]);
    }

    #[test]
    fn received_lists_are_checked_and_only_newer_ones_kept() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let dir = test_dir
            .path()
            .join(format!("dyapp-received-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = DenyStore::open(&dir.join("deny.db")).unwrap();
        let keypair = libp2p::identity::Keypair::generate_ed25519();
        let peer = keypair.public().to_peer_id();
        let key = signer(&keypair).unwrap();
        let record = sign(&key, &["b".into(), "a".into()].into());
        let list = verify(&record, &peer).unwrap();
        assert_eq!(list.entries, ["a", "b"]);
        assert!(
            verify(&record, &PeerId::random()).is_none(),
            "another node's list"
        );
        let mut forged = record.clone();
        forged.payload.push(0);
        assert!(verify(&forged, &peer).is_none());
        let id = peer.to_string();
        assert!(store.keep_received(&id, list.time, &record).unwrap());
        assert!(store.add("203.0.113.0/24", "").unwrap());
        // Both lists survive a restart, and a replay of the kept list is still not newer.
        drop(store);
        let store = DenyStore::open(&dir.join("deny.db")).unwrap();
        assert!(store.entries().unwrap().contains("203.0.113.0/24"));
        assert!(
            !store.keep_received(&id, list.time, &record).unwrap(),
            "not newer"
        );
        assert!(store.keep_received(&id, list.time + 1, &record).unwrap());
        let received = store.received().unwrap();
        assert_eq!(received.len(), 1);
        assert_eq!(received[0].2, record);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
