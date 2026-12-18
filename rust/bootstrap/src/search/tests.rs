//! Search index tests.
use super::*;
use dyapp_identity::Identity;

const RELEASED_SEARCH_DDL: &str = "
CREATE TABLE IF NOT EXISTS `profile` (`key` BLOB PRIMARY KEY, `topic` INTEGER NOT NULL,
  `version` INTEGER NOT NULL, `country` TEXT, `income_from` INTEGER,
  `income_to` INTEGER, `has_kids` INTEGER, `wants_more_kids` INTEGER, `relationship_goal` INTEGER,
  `career_ambition` INTEGER, `education_level` INTEGER, `orientation` INTEGER, `role_preference` INTEGER,
  `zodiac` INTEGER, `financial_philosophy` INTEGER, `employment_status` INTEGER, `fitness_level` INTEGER,
  `place` TEXT, `gender` INTEGER, `photo_count` INTEGER, `r` INTEGER NOT NULL,
  `birth_earliest` INTEGER, `birth_latest` INTEGER, `height` INTEGER, `smoking` INTEGER, `drinking` INTEGER,
  `tattoos` INTEGER, `marital_status` INTEGER, `pets` INTEGER, `seeking_age_from` INTEGER,
  `seeking_age_to` INTEGER) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS `profile_place` ON `profile` (`country`, `place`, `r`);
CREATE INDEX IF NOT EXISTS `profile_country` ON `profile` (`country`, `r`);
CREATE INDEX IF NOT EXISTS `profile_r` ON `profile` (`r`);
CREATE TABLE IF NOT EXISTS `interest` (`key` BLOB, `interest` TEXT,
  PRIMARY KEY (`key`, `interest`)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS `seeking_gender` (`key` BLOB, `gender` INTEGER,
  PRIMARY KEY (`key`, `gender`)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS `record` (`key` BLOB PRIMARY KEY, `record` BLOB NOT NULL) WITHOUT ROWID;
-- Every known key, tombstones too: version, limits and heartbeat for expiry and eviction.
CREATE TABLE IF NOT EXISTS `key` (`key` BLOB PRIMARY KEY, `topic` INTEGER NOT NULL,
  `version` INTEGER NOT NULL, `deleted` INTEGER NOT NULL, `updated` INTEGER NOT NULL,
  `heartbeat` INTEGER NOT NULL, `beat_day` INTEGER NOT NULL, `beats` INTEGER NOT NULL,
  `first_seen` INTEGER NOT NULL DEFAULT 0, `bytes` INTEGER NOT NULL DEFAULT 0)
  WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS `key_heartbeat` ON `key` (`heartbeat`);
CREATE INDEX IF NOT EXISTS `key_topic` ON `key` (`topic`, `key`);
CREATE INDEX IF NOT EXISTS `key_first_seen` ON `key` (`first_seen`, `bytes`);
CREATE TABLE IF NOT EXISTS `digest` (`topic` INTEGER, `bucket` INTEGER, `hash` BLOB,
  PRIMARY KEY (`topic`, `bucket`)) WITHOUT ROWID;
-- Newcomer and place-count bookkeeping.
CREATE TABLE IF NOT EXISTS `place_count` (`country` TEXT NOT NULL, `place` TEXT NOT NULL,
  `n` INTEGER NOT NULL, PRIMARY KEY (`country`, `place`)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS `place_count_n` ON `place_count` (`n`);
CREATE TABLE IF NOT EXISTS `meta` (`name` TEXT PRIMARY KEY, `value` INTEGER NOT NULL)
  WITHOUT ROWID;
INSERT OR IGNORE INTO `meta` (`name`, `value`)
  VALUES ('created', CAST(strftime('%s', 'now') AS INTEGER));
";

#[test]
fn released_search_index_preserves_signed_record_and_place_count() {
    let dir = dyapp_test_support::test_dir().unwrap();
    let path = dir.path().join("profiles-idx.db");
    // DDL from the v0.0.1 tag (83d448678).
    Connection::open(&path)
        .unwrap()
        .execute_batch(RELEASED_SEARCH_DDL)
        .unwrap();
    let config = crate::config::Search::default();
    let index = SearchIndex::open(&path, &config).unwrap();
    let identity = Identity::from_secret(&[7; 32]);
    let (key, profile, signed) = signed(&identity, profile(1));
    assert_eq!(
        index.put(&key, &profile, &signed, 42, false).unwrap(),
        Put::Stored
    );
    drop(index);

    let index = SearchIndex::open(&path, &config).unwrap();
    let encoded: Vec<u8> = index.column("SELECT `record` FROM `record` WHERE `key` = ?", &key);
    assert_eq!(encoded, signed.encode_to_vec());
    let record = SignedRecord::decode(encoded.as_slice()).unwrap();
    assert_eq!(
        dyapp_profile::verify_historical(&record).unwrap().peer_id,
        identity.peer_id()
    );
    assert_eq!(index.place_counts(), [(profile.country, profile.place, 1)]);
    assert_eq!(index.recount(), index.place_counts());
}

pub(super) fn index() -> (dyapp_test_support::TestDir, SearchIndex) {
    sized(1 << 40)
}

pub(super) fn sized(max_bytes: u64) -> (dyapp_test_support::TestDir, SearchIndex) {
    quota(max_bytes, 0.10)
}

pub(super) fn quota(
    max_bytes: u64,
    newcomer_share: f64,
) -> (dyapp_test_support::TestDir, SearchIndex) {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let dir = test_dir
        .path()
        .join("case-352")
        .to_string_lossy()
        .into_owned();
    std::fs::create_dir_all(&dir).unwrap();
    let search = crate::config::Search {
        max_bytes,
        newcomer_share,
        ..crate::config::Search::default()
    };
    let index = SearchIndex::open(&Path::new(&dir).join("profiles-idx.db"), &search).unwrap();
    (test_dir, index)
}

/// Puts `n` new keys at `place` from `now` on; `limit = false` inside the first
/// `newcomer_days` stores established keys.
pub(super) fn put_at(
    index: &SearchIndex,
    place: &str,
    n: usize,
    now: i64,
    limit: bool,
) -> Vec<[u8; 32]> {
    (0..n)
        .map(|i| {
            let profile = Profile {
                place: place.into(),
                ..profile(1)
            };
            let (key, p, r) = signed(&Identity::try_generate().unwrap(), profile);
            let at = now + i64::try_from(i).unwrap();
            assert_eq!(index.put(&key, &p, &r, at, limit).unwrap(), Put::Stored);
            key
        })
        .collect()
}

pub(super) fn signed(identity: &Identity, profile: Profile) -> ([u8; 32], Profile, SignedRecord) {
    let record = profile.sign(identity);
    let key = dyapp_identity::key_hash(&identity.public_key());
    (key, profile, record)
}

pub(super) fn profile(version: u64) -> Profile {
    Profile {
        version,
        birth_year: Some(1996),
        country: "DE".into(),
        place: "2950159".into(),
        interests: vec!["chess".into()],
        seeking_genders: vec![1, 3],
        ..Profile::default()
    }
}

pub(super) type Counts = Vec<(String, String, i64)>;

impl SearchIndex {
    fn rows(&self, sql: &str) -> Counts {
        let db = lock(&self.db).unwrap();
        let mut statement = db.prepare(sql).unwrap();
        let rows = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap();
        rows.collect::<rusqlite::Result<_>>().unwrap()
    }

    pub(super) fn place_counts(&self) -> Counts {
        self.rows("SELECT * FROM `place_count` ORDER BY 1, 2")
    }

    pub(super) fn recount(&self) -> Counts {
        self.rows("SELECT `country`, `place`, COUNT(*) FROM `profile` GROUP BY 1, 2 ORDER BY 1, 2")
    }

    pub(super) fn column<T: rusqlite::types::FromSql>(&self, sql: &str, key: &[u8; 32]) -> T {
        lock(&self.db)
            .unwrap()
            .query_row(sql, [&key[..]], |row| row.get(0))
            .unwrap()
    }
}

pub(super) fn fill(index: &SearchIndex, n: u64, from: i64) -> Vec<[u8; 32]> {
    (0..n)
        .map(|i| {
            let (key, p, r) = signed(&Identity::try_generate().unwrap(), profile(1));
            let now = from + i64::try_from(i).unwrap();
            index.put(&key, &p, &r, now, true).unwrap();
            key
        })
        .collect()
}

pub(super) fn assert_digest_consistent(index: &SearchIndex) {
    for topic in 0..SEARCH_TOPICS {
        let rows = index.inventory(topic, &[], &[], u32::MAX).unwrap();
        let mut expected = vec![[0; 32]; 256];
        for (key, version) in &rows {
            xor(
                &mut expected[(slot(key) >> 8) as usize],
                &row_hash(key, *version),
            );
        }
        assert_eq!(index.digest(topic).unwrap(), expected);
        for bucket in 0..=255u8 {
            let (sub, scanned) = index.sub_digest(topic, bucket).unwrap();
            let mut sum = [0; 32];
            for hash in sub {
                xor(&mut sum, &hash);
            }
            assert_eq!(sum, expected[usize::from(bucket)]);
            assert_eq!(
                scanned,
                rows.iter()
                    .filter(|(key, _)| slot(key) >> 8 == u32::from(bucket))
                    .count()
            );
        }
    }
}

#[test]
fn digest_rebuilt_on_open() {
    let (_index_test_dir, index) = index();
    fill(&index, 20, 0);
    let path = index.path.clone();
    lock(&index.db)
        .unwrap()
        .execute("UPDATE `digest` SET `hash` = ?", [vec![1u8; 32]])
        .unwrap();
    drop(index);
    let index = SearchIndex::open(&path, &crate::config::Search::default()).unwrap();
    assert_digest_consistent(&index);
    // Older binaries do not update the derived table.
    lock(&index.db)
        .unwrap()
        .execute("DROP TABLE `digest`", [])
        .unwrap();
    drop(index);
    assert_digest_consistent(&SearchIndex::open(&path, &crate::config::Search::default()).unwrap());
}

#[test]
fn unknown_places_go_to_the_country_bucket() {
    let (_index_test_dir, index) = index();
    let mut keys = vec![];
    for place in ["2950159", "999999999", "berlin", ""] {
        let profile = Profile {
            place: place.into(),
            ..profile(1)
        };
        let (key, p, r) = signed(&Identity::try_generate().unwrap(), profile);
        index.put(&key, &p, &r, 1_000, true).unwrap();
        keys.push(key);
    }
    let stored: Vec<String> = keys
        .iter()
        .map(|k| index.column("SELECT `place` FROM `profile` WHERE `key` = ?", k))
        .collect();
    assert_eq!(stored, ["2950159", "", "", ""]);
    let expected: Counts = vec![
        ("DE".into(), String::new(), 3),
        ("DE".into(), "2950159".into(), 1),
    ];
    assert_eq!(index.place_counts(), expected);
}

#[test]
fn place_counts_follow_put_remove_and_expiry() {
    let (_index_test_dir, index) = index();
    let id = Identity::try_generate().unwrap();
    let (key, p, r) = signed(&id, profile(1));
    index.put(&key, &p, &r, 1_000, true).unwrap();
    let moved = Profile {
        place: "2911298".into(),
        ..profile(2)
    };
    let (_, p, r) = signed(&id, moved);
    index.put(&key, &p, &r, 2_000, true).unwrap();
    assert_eq!(index.place_counts(), index.recount());
    assert_eq!(index.place_counts().len(), 1);
    let (_, p, r) = signed(&id, Profile::tombstone(3, 0, 0));
    index.put(&key, &p, &r, 3_000, true).unwrap();
    assert_eq!(index.place_counts(), vec![]);
    fill(&index, 10, 4_000);
    assert_eq!(index.place_counts(), index.recount());
    index.expire(i64::MAX).unwrap();
    assert_eq!(index.place_counts(), vec![]);
}

#[test]
fn first_seen_and_bytes_are_kept() {
    let (_index_test_dir, index) = index();
    let id = Identity::try_generate().unwrap();
    let (key, p, r) = signed(&id, profile(1));
    index.put(&key, &p, &r, 1_000, true).unwrap();
    let (_, p, r) = signed(&id, profile(2));
    index.put(&key, &p, &r, 5_000, true).unwrap();
    let first_seen: i64 = index.column("SELECT `first_seen` FROM `key` WHERE `key` = ?", &key);
    let bytes: i64 = index.column("SELECT `bytes` FROM `key` WHERE `key` = ?", &key);
    assert_eq!(first_seen, 1_000);
    assert_eq!(bytes, i64::try_from(r.encoded_len()).unwrap());
}

#[test]
fn maintenance_frees_expired_pages_of_the_index() {
    let (_index_test_dir, index) = index();
    put_at(&index, "2950159", 300, 1, false);
    assert_eq!(index.expire(i64::MAX).unwrap(), 300);
    let free = index.maintain(1).unwrap();
    assert!(free > 10, "{free}");
    assert_eq!(index.maintain(10).unwrap(), free - 10);
    assert_eq!(index.maintain(u32::MAX).unwrap(), 0);
}
