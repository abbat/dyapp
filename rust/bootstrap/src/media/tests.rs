use super::*;

#[test]
fn keep_put_get_and_drop() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let dir = test_dir.path().join("case-117");
    let media = MediaStore::open(&dir).unwrap();
    let (a, b) = (vec![1u8; 100], vec![2u8; 300]);
    let (ha, hb) = (
        dyapp_identity::sha256(&a).to_vec(),
        dyapp_identity::sha256(&b).to_vec(),
    );

    assert_eq!(media.put("alice", &a, 1000).unwrap(), Put::NotListed);
    let both = [ha.clone(), hb.clone()];
    assert_eq!(
        media.keep("alice", 1, &both, 10).unwrap(),
        Some(both.to_vec())
    );
    assert_eq!(media.keep("alice", 1, &[], 10).unwrap(), None, "stale");
    assert_eq!(media.put("alice", &a, 1000).unwrap(), Put::Stored);
    assert_eq!(media.put("alice", &a, 1000).unwrap(), Put::Stored, "repeat");
    assert_eq!(
        media.put("alice", &a, 0).unwrap(),
        Put::OverQuota,
        "lowered quota"
    );
    assert_eq!(media.put("alice", &b, 350).unwrap(), Put::OverQuota);
    assert_eq!(media.get(&ha).unwrap(), Some(a.clone()));
    assert_eq!(media.get(&hb).unwrap(), None);

    check_shared_blob_lifecycle(&media, a, &ha, hb);
}

fn check_shared_blob_lifecycle(media: &MediaStore, a: Vec<u8>, ha: &[u8], hb: Vec<u8>) {
    // Bob lists the same blob: stored once, kept while either lists it.
    assert_eq!(
        media.keep("bob", 5, &[ha.to_vec()], 10).unwrap(),
        Some(vec![])
    );
    assert_eq!(media.put("bob", &a, 1000).unwrap(), Put::Stored);
    assert_eq!(media.usage().unwrap().0, 100);
    assert_eq!(
        media
            .keep("alice", 2, std::slice::from_ref(&hb), 20)
            .unwrap(),
        Some(vec![hb])
    );
    assert_eq!(media.get(ha).unwrap(), Some(a));
    assert_eq!(media.keep("bob", 6, &[], 20).unwrap(), Some(vec![]));
    assert_eq!(media.get(ha).unwrap(), None);
    assert_eq!(media.usage().unwrap().0, 0);
}

#[test]
fn keep_refresh_uses_signed_time_and_preserves_the_list() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let dir = test_dir.path().join("case-2056");
    let media = MediaStore::open(&dir).unwrap();
    let hashes = vec![vec![1; 32]];
    assert_eq!(
        media.keep("alice", 1, &hashes, 100).unwrap(),
        Some(hashes.clone())
    );
    assert_eq!(media.keep("alice", 1, &hashes, 100).unwrap(), None);
    assert_eq!(media.keep("alice", 1, &hashes, 90).unwrap(), None);
    assert_eq!(
        media.keep("alice", 1, &hashes, 110).unwrap(),
        Some(hashes.clone())
    );
    assert_eq!(media.keep("alice", 1, &[], 120).unwrap(), None);
    let db = lock(&media.db).unwrap();
    let seen: i64 = db
        .query_row(
            "SELECT `last_seen` FROM `owners` WHERE `owner` = 'alice'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(seen, 110);
}

#[test]
fn expiry_keeps_shared_and_attached_blobs_and_honours_refresh() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let dir = test_dir.path().join("case-3026");
    let media = MediaStore::open(&dir).unwrap();
    let data = vec![1; 100];
    let hash = dyapp_identity::sha256(&data).to_vec();
    let hashes = std::slice::from_ref(&hash);
    media.keep("alice", 1, hashes, 100).unwrap();
    media.keep("bob", 1, hashes, 110).unwrap();
    media.put("alice", &data, 1000).unwrap();
    // The single upload fulfils both lists and is counted while either owner holds it.
    assert_eq!(media.keep("bob", 1, hashes, 111).unwrap(), Some(vec![]));
    assert_eq!(media.expire_owners(100).unwrap(), 1);
    assert_eq!(media.get(&hash).unwrap(), Some(data.clone()));
    media.keep("bob", 1, hashes, 150).unwrap();
    assert_eq!(media.expire_owners(120).unwrap(), 0);
    let release = dyapp_identity::sha256(b"secret");
    assert_eq!(
        media
            .attach("sender", &release, hashes, 1000, 1, 10)
            .unwrap(),
        Attached::Missing(vec![])
    );
    assert_eq!(media.expire_owners(150).unwrap(), 2);
    assert_eq!(media.get(&hash).unwrap(), Some(data));
    assert_eq!(media.expire(1000).unwrap(), 1);
    assert_eq!(media.get(&hash).unwrap(), None);
}

#[test]
fn eviction_drops_attachments_then_oldest_keeps_and_stops_at_target() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let dir = test_dir.path().join("case-4363");
    let media = MediaStore::open(&dir).unwrap();
    let blobs: Vec<Vec<u8>> = (1..=4).map(|byte| vec![byte; 100]).collect();
    let hashes: Vec<Vec<u8>> = blobs
        .iter()
        .map(|data| dyapp_identity::sha256(data).to_vec())
        .collect();
    for (owner, index, time) in [("old", 0, 100), ("young", 1, 200)] {
        media
            .keep(owner, 1, std::slice::from_ref(&hashes[index]), time)
            .unwrap();
        media.put(owner, &blobs[index], 1000).unwrap();
    }
    for (index, created) in [(2, 30), (3, 10), (0, 5)] {
        let release = vec![u8::try_from(index).unwrap(); 32];
        media
            .attach(
                "sender",
                &release,
                std::slice::from_ref(&hashes[index]),
                1000,
                created,
                10,
            )
            .unwrap();
        media.put("sender", &blobs[index], 1000).unwrap();
    }
    assert_eq!(media.usage().unwrap().0, 400);
    media.evict(380).unwrap(); // 95% of 400; shared attachment frees no bytes.
    assert_eq!(media.usage().unwrap().0, 300);
    assert_eq!(media.get(&hashes[3]).unwrap(), None);
    assert_eq!(media.get(&hashes[2]).unwrap(), Some(blobs[2].clone()));
    assert_eq!(media.get(&hashes[0]).unwrap(), Some(blobs[0].clone()));
    media.evict(100).unwrap();
    assert_eq!(media.usage().unwrap().0, 100);
    assert_eq!(media.get(&hashes[0]).unwrap(), None);
    assert_eq!(media.get(&hashes[2]).unwrap(), None);
    assert_eq!(media.get(&hashes[1]).unwrap(), Some(blobs[1].clone()));
}

#[test]
fn assembled_blobs_expire_when_idle_and_go_first_under_the_disk_guard() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let dir = test_dir.path().join("case-6143");
    let media = MediaStore::open(&dir).unwrap();
    let attached = vec![1u8; 100];
    let hash = dyapp_identity::sha256(&attached).to_vec();
    media
        .attach(
            "sender",
            &[9; 32],
            std::slice::from_ref(&hash),
            1000,
            10,
            10,
        )
        .unwrap();
    media.put("sender", &attached, 1000).unwrap();
    let (old, recent) = ([2u8; 32], [3u8; 32]);
    media.cache(&old, &[2; 50], 100).unwrap();
    media.cache(&recent, &[3; 50], 100).unwrap();
    assert_eq!(media.cached(&recent, 200).unwrap(), Some(vec![3; 50]));
    assert_eq!(media.usage().unwrap().0, 200);
    assert_eq!(media.expire_cache(150).unwrap(), 1);
    assert_eq!(media.cached(&old, 300).unwrap(), None);
    assert_eq!(media.usage().unwrap().0, 150);

    media.cache(&old, &[2; 50], 100).unwrap();
    media.evict(100).unwrap();
    assert_eq!(media.cached(&old, 300).unwrap(), None);
    assert_eq!(media.cached(&recent, 300).unwrap(), None);
    assert_eq!(media.get(&hash).unwrap(), Some(attached), "attachment kept");

    media.cache(&old, &[2; 50], 400).unwrap();
    assert!(media.purge(&old).unwrap());
    assert_eq!(media.cached(&old, 500).unwrap(), None);
    assert_eq!(media.usage().unwrap().0, 100);
}

#[test]
fn attach_put_release_and_expire() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let dir = test_dir.path().join("case-7596");
    let media = MediaStore::open(&dir).unwrap();
    let (a, b) = (vec![1u8; 100], vec![2u8; 300]);
    let (ha, hb) = (
        dyapp_identity::sha256(&a).to_vec(),
        dyapp_identity::sha256(&b).to_vec(),
    );
    let (s1, s2) = (b"one".as_slice(), b"two".as_slice());
    let (r1, r2) = (dyapp_identity::sha256(s1), dyapp_identity::sha256(s2));

    let ha1 = std::slice::from_ref(&ha);
    assert_eq!(
        media.attach("alice", &r1, ha1, 100, 1, 1).unwrap(),
        Attached::Missing(vec![ha.clone()])
    );
    assert_eq!(
        media.attach("alice", &r2, ha1, 100, 1, 1).unwrap(),
        Attached::Full,
        "max"
    );
    assert_eq!(
        media.attach("alice", &r1, ha1, 100, 1, 1).unwrap(),
        Attached::Missing(vec![ha.clone()])
    );
    assert_eq!(media.put("bob", &a, 1000).unwrap(), Put::NotListed);
    assert_eq!(media.put("alice", &a, 1000).unwrap(), Put::Stored);
    // Kept and attached: counted for both.
    media
        .keep("alice", 1, std::slice::from_ref(&hb), 10)
        .unwrap();
    assert_eq!(media.put("alice", &b, 350).unwrap(), Put::OverQuota);
    assert_eq!(media.put("alice", &b, 400).unwrap(), Put::Stored);
    assert_eq!(media.usage().unwrap().0, 400);

    assert!(!media.release(s2).unwrap());
    assert!(media.release(s1).unwrap());
    assert_eq!(media.get(&ha).unwrap(), None);
    assert_eq!(media.get(&hb).unwrap(), Some(b.clone()));

    check_attached_blob_expiry(&media, b, &hb, r2, s2);
}

fn check_attached_blob_expiry(media: &MediaStore, b: Vec<u8>, hb: &[u8], r2: [u8; 32], s2: &[u8]) {
    // An attached blob that is also kept survives its expiry.
    let hb1 = [hb.to_vec()];
    assert_eq!(
        media.attach("alice", &r2, &hb1, 50, 2, 1).unwrap(),
        Attached::Missing(vec![])
    );
    assert_eq!(media.put("alice", &b, 1000).unwrap(), Put::Stored);
    assert_eq!(media.expire(49).unwrap(), 0);
    assert_eq!(media.expire(50).unwrap(), 1);
    assert_eq!(media.get(hb).unwrap(), Some(b));
    assert!(!media.release(s2).unwrap());
}

#[test]
fn a_released_attachment_is_refused_until_its_expiry() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let dir = test_dir.path().join("case-9835");
    let media = MediaStore::open(&dir).unwrap();
    let data = vec![1u8; 100];
    let hashes = [dyapp_identity::sha256(&data).to_vec()];
    let release = dyapp_identity::sha256(b"secret");
    let attach = || {
        media
            .attach("alice", &release, &hashes, 100, 1, 10)
            .unwrap()
    };
    assert_eq!(attach(), Attached::Missing(hashes.to_vec()));
    assert_eq!(media.put("alice", &data, 1000).unwrap(), Put::Stored);
    assert!(media.release(b"secret").unwrap());

    assert_eq!(attach(), Attached::Released);
    assert_eq!(media.put("alice", &data, 1000).unwrap(), Put::NotListed);
    assert_eq!(media.get(&hashes[0]).unwrap(), None);
    assert!(!media.release(b"secret").unwrap());
    assert_eq!(media.expire(99).unwrap(), 0);
    assert_eq!(attach(), Attached::Released);
    // At the attachment's expiry the release record goes too.
    media.expire(100).unwrap();
    assert_eq!(attach(), Attached::Missing(hashes.to_vec()));
}

#[test]
fn keeps_after_resumes_skips_unsigned_and_uses_an_index() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let dir = test_dir.path().join("case-11013");
    let media = MediaStore::open(&dir).unwrap();
    let record = |n: u8| SignedRecord {
        payload: vec![n],
        ..SignedRecord::default()
    };
    let keep = proto::MediaKeep {
        version: 1,
        time: 10,
        ..Default::default()
    };
    media.keep_signed("a", &keep, &record(1)).unwrap();
    media.keep("b", 1, &[], 10).unwrap();
    media.keep_signed("c", &keep, &record(3)).unwrap();

    let all = media.keeps_after("", 10).unwrap();
    assert_eq!(
        all,
        vec![("a".to_string(), record(1)), ("c".to_string(), record(3))],
        "unsigned b skipped"
    );
    assert_eq!(media.keeps_after("a", 1).unwrap(), all[1..]);
    assert_eq!(
        media.keeps_after("c", 10).unwrap(),
        [] as [(std::string::String, dyapp_identity::SignedRecord); 0]
    );
    crate::storage::assert_indexed(&lock(&media.db).unwrap(), KEEPS_AFTER);
}

#[test]
fn directory_sync_covers_new_ancestors_before_metadata_commit() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let media = MediaStore::open(&test_dir).unwrap();
    let data = vec![7; 100];
    let hash = dyapp_identity::sha256(&data).to_vec();
    media
        .keep("alice", 1, std::slice::from_ref(&hash), 10)
        .unwrap();
    let mut synced = Vec::new();
    media
        .put_with("alice", &data, 1000, |dir| {
            synced.push(dir.to_path_buf());
            sync_directory(dir)
        })
        .unwrap();
    let path = media.path(&hash);
    let parent = path.parent().unwrap();
    assert_eq!(
        synced,
        vec![
            parent.to_path_buf(),
            parent.parent().unwrap().to_path_buf(),
            media.dir.clone(),
        ]
    );
    assert_eq!(media.usage().unwrap().0, 100);
}

#[cfg(unix)]
#[test]
fn directory_sync_reports_missing_directory() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    assert!(sync_directory(&test_dir.path().join("missing")).is_err());
}

#[test]
fn directory_sync_failure_leaves_no_durable_metadata_and_retry_succeeds() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let media = MediaStore::open(&test_dir).unwrap();
    let data = vec![8; 100];
    let hash = dyapp_identity::sha256(&data).to_vec();
    media
        .keep("alice", 1, std::slice::from_ref(&hash), 10)
        .unwrap();
    let result = media.put_with("alice", &data, 1000, |_| {
        Err(storage_error("injected directory sync failure"))
    });
    assert!(result.is_err());
    assert_eq!(media.get(&hash).unwrap(), Some(data.clone()));
    assert_eq!(media.usage().unwrap().0, 0);
    assert_eq!(media.put("alice", &data, 1000).unwrap(), Put::Stored);
    assert_eq!(media.usage().unwrap().0, 100);
}

#[test]
fn database_failure_after_sync_does_not_publish_blob_metadata() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let dir = test_dir.to_path_buf();
    let media = MediaStore::open(&dir).unwrap();
    let data = vec![10; 100];
    let hash = dyapp_identity::sha256(&data).to_vec();
    media
        .keep("alice", 1, std::slice::from_ref(&hash), 10)
        .unwrap();
    lock(&media.db)
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER `fail_blob_update` BEFORE UPDATE ON `blobs`
             BEGIN SELECT RAISE(ABORT, 'injected blob update failure'); END;",
        )
        .unwrap();
    assert!(media.put("alice", &data, 1000).is_err());
    assert_eq!(media.get(&hash).unwrap(), Some(data));
    assert_eq!(media.usage().unwrap().0, 0);
    lock(&media.db)
        .unwrap()
        .execute_batch("DROP TRIGGER `fail_blob_update`")
        .unwrap();
    drop(media);

    let media = MediaStore::open(&dir).unwrap();
    assert_eq!(media.usage().unwrap().0, 0);
    assert_eq!(
        media
            .keep("alice", 2, std::slice::from_ref(&hash), 20)
            .unwrap(),
        Some(vec![hash])
    );
}

const RELEASED_MEDIA_DDL: &str = "CREATE TABLE IF NOT EXISTS `owners` (
            `owner` TEXT PRIMARY KEY, `version` INTEGER NOT NULL,
            `last_seen` INTEGER NOT NULL, `record` BLOB,
            `history_bytes` INTEGER NOT NULL DEFAULT 0 CHECK (`history_bytes` >= 0)
         );
         CREATE TABLE IF NOT EXISTS `blobs` (
            `owner` TEXT NOT NULL, `hash` BLOB NOT NULL, `size` INTEGER, `cost` INTEGER,
            PRIMARY KEY (`owner`, `hash`)
         );";

#[test]
fn released_media_store_preserves_signed_keep_and_blob() {
    use dyapp_identity::{Domain, Identity};

    let dir = dyapp_test_support::test_dir().unwrap();
    let data = b"released media fixture";
    let hash = dyapp_identity::sha256(data).to_vec();
    let key = Identity::from_secret(&[7; 32]);
    let owner = key.peer_id();
    let keep = proto::MediaKeep {
        version: 1,
        hashes: vec![hash.clone()],
        time: 42,
    };
    let record = key.sign(Domain::MediaKeep, keep.encode_to_vec());
    let filename = hex(&hash);
    let blob_dir = dir
        .path()
        .join("data")
        .join(&filename[..2])
        .join(&filename[2..4]);
    fs::create_dir_all(&blob_dir).unwrap();
    fs::write(blob_dir.join(&filename), data).unwrap();

    let db = Connection::open(dir.path().join("media.db")).unwrap();
    // v0.0.1 (83d448678) owner and blob tables before the remaining schema setup.
    db.execute_batch(RELEASED_MEDIA_DDL).unwrap();
    db.execute(
        "INSERT INTO `owners` (`owner`, `version`, `last_seen`, `record`) VALUES (?, ?, ?, ?)",
        rusqlite::params![owner, 1, 42, record.encode_to_vec()],
    )
    .unwrap();
    let size = i64::try_from(data.len()).unwrap();
    db.execute(
        "INSERT INTO `blobs` (`owner`, `hash`, `size`, `cost`) VALUES (?, ?, ?, ?)",
        rusqlite::params![owner, hash, size, size],
    )
    .unwrap();
    drop(db);

    let media = MediaStore::open(dir.path()).unwrap();
    let keeps = media.keeps_after("", 2).unwrap();
    assert_eq!(keeps, [(owner.clone(), record)]);
    assert_eq!(keeps[0].1.verify(Domain::MediaKeep).unwrap(), owner);
    assert_eq!(media.get(&hash).unwrap(), Some(data.to_vec()));
    assert_eq!(media.usage().unwrap().0, u64::try_from(size).unwrap());
}

#[test]
fn reopen_clears_missing_blob_accounting_and_requests_reupload() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let dir = test_dir.to_path_buf();
    let media = MediaStore::open(&dir).unwrap();
    let data = vec![9; 100];
    let hash = dyapp_identity::sha256(&data).to_vec();
    media
        .keep("alice", 1, std::slice::from_ref(&hash), 10)
        .unwrap();
    media.put("alice", &data, 1000).unwrap();
    std::fs::remove_file(media.path(&hash)).unwrap();
    drop(media);

    let media = MediaStore::open(&dir).unwrap();
    assert_eq!(media.get(&hash).unwrap(), None);
    assert_eq!(media.usage().unwrap().0, 0);
    assert_eq!(
        media
            .keep("alice", 2, std::slice::from_ref(&hash), 20)
            .unwrap(),
        Some(vec![hash.clone()])
    );
    assert_eq!(media.put("alice", &data, 1000).unwrap(), Put::Stored);
}

#[test]
fn only_a_missing_file_reads_as_absent() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let dir = test_dir.path().join("case-15755");
    let media = MediaStore::open(&dir).unwrap();
    let hash = [4u8; 32];
    media.cache(&hash, &[4; 50], 100).unwrap();
    std::fs::remove_file(media.cache.join(hex(&hash))).unwrap();
    assert_eq!(media.cached(&hash, 200).unwrap(), None);
    assert_eq!(media.usage().unwrap().0, 0, "stale metadata dropped");

    media.cache(&hash, &[4; 50], 100).unwrap();
    std::fs::remove_file(media.cache.join(hex(&hash))).unwrap();
    std::fs::create_dir(media.cache.join(hex(&hash))).unwrap();
    assert!(media.cached(&hash, 200).is_err());

    std::fs::create_dir_all(media.path(&hash)).unwrap();
    assert!(media.get(&hash).is_err());
    assert_eq!(media.get(&[5u8; 32]).unwrap(), None);
}

#[test]
fn expiry_keeps_metadata_until_file_removal_and_recovers_after_reopen() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let dir = test_dir.path().join(uuid::Uuid::new_v4().to_string());
    let media = MediaStore::open(&dir).unwrap();
    let hash = [6u8; 32];
    let path = media.cache.join(hex(&hash));
    media.cache(&hash, &[6; 50], 100).unwrap();

    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    assert!(media.expire_cache(150).is_err());
    assert_eq!(media.usage().unwrap().0, 50);
    std::fs::remove_dir(&path).unwrap();

    lock(&media.db)
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER `fail_cache_delete` BEFORE DELETE ON `cache`
         BEGIN SELECT RAISE(ABORT, 'injected cache delete failure'); END;",
        )
        .unwrap();
    assert!(media.expire_cache(150).is_err());
    assert!(!path.exists());
    assert_eq!(media.usage().unwrap().0, 50);
    lock(&media.db)
        .unwrap()
        .execute_batch("DROP TRIGGER `fail_cache_delete`")
        .unwrap();

    drop(media);
    let media = MediaStore::open(&dir).unwrap();
    assert_eq!(media.cached(&hash, 200).unwrap(), None);
    assert_eq!(media.usage().unwrap().0, 0);
}

#[test]
fn disk_guard_retries_metadata_deletion_after_the_file_is_gone() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let dir = test_dir.path().join(uuid::Uuid::new_v4().to_string());
    let media = MediaStore::open(&dir).unwrap();
    let hash = [7u8; 32];
    let path = media.cache.join(hex(&hash));
    media.cache(&hash, &[7; 50], 100).unwrap();
    let db = lock(&media.db).unwrap();
    db.execute_batch(
        "CREATE TRIGGER `fail_cache_delete` BEFORE DELETE ON `cache`
         BEGIN SELECT RAISE(ABORT, 'injected cache delete failure'); END;",
    )
    .unwrap();
    assert!(media.evict_cache(&db, 0).is_err());
    assert!(!path.exists());
    db.execute_batch("DROP TRIGGER `fail_cache_delete`")
        .unwrap();
    assert_eq!(media.evict_cache(&db, 0).unwrap(), 1);
    drop(db);
    assert_eq!(media.usage().unwrap().0, 0);
}
