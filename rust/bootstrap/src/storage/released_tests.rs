use super::*;
use dyapp_identity::Identity;
use dyapp_profile::Profile;

#[test]
fn released_schema_fixture_directories_contain_no_sqlite_files() {
    let bootstrap = Path::new(env!("CARGO_MANIFEST_DIR"));
    let client = bootstrap.join("../client/tests/fixtures");
    let fixtures = bootstrap.join("tests/fixtures");
    assert!(fixtures.join("bootstrap-v0.0.1").is_dir());
    for directory in [&fixtures, &client] {
        assert_eq!(
            find_sqlite_fixture(directory).unwrap(),
            None,
            "use a SQL dump for historical fixtures under {}",
            directory.display()
        );
    }
}

fn find_sqlite_fixture(directory: &Path) -> std::io::Result<Option<std::path::PathBuf>> {
    use std::io::{ErrorKind, Read};

    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let signature = b"SQLite format 3\0";
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            if let Some(binary) = find_sqlite_fixture(&path)? {
                return Ok(Some(binary));
            }
            continue;
        }
        if kind.is_file() {
            let mut prefix = Vec::with_capacity(signature.len());
            std::fs::File::open(&path)?
                .take(signature.len() as u64)
                .read_to_end(&mut prefix)?;
            if prefix == signature {
                return Ok(Some(path));
            }
        }
    }
    Ok(None)
}

#[test]
fn sqlite_fixture_guard_detects_a_nested_database_renamed_to_sql() {
    let dir = dyapp_test_support::test_dir().unwrap();
    let fixture = dir.path().join("v0.0.2");
    assert_eq!(find_sqlite_fixture(&fixture).unwrap(), None);
    std::fs::create_dir(&fixture).unwrap();
    std::fs::write(fixture.join("schema.sql"), "SELECT X'0001';\n").unwrap();
    assert_eq!(find_sqlite_fixture(dir.path()).unwrap(), None);

    let renamed = fixture.join("snapshot.sql");
    Connection::open(&renamed)
        .unwrap()
        .execute_batch("CREATE TABLE `history` (`record` BLOB);")
        .unwrap();
    assert_eq!(find_sqlite_fixture(dir.path()).unwrap(), Some(renamed));
}

#[test]
fn published_bootstrap_databases_reopen_with_signed_records_intact() {
    use crate::rate_limit::AbuseStore;

    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/bootstrap-v0.0.1");
    let dir = dyapp_test_support::test_dir().unwrap();
    // The text fixture has a repository-required newline outside the released blob.
    let text = std::fs::read_to_string(fixture.join("media-blob.txt")).unwrap();
    let data = text.strip_suffix('\n').unwrap().as_bytes().to_vec();
    let hash = dyapp_identity::sha256(&data);
    let blob = dir
        .path()
        .join("data/c9/63/c96395219de7d276b0517c7b090a8d320e8ce8f2b839479cf509e58cbfe7cf22");
    std::fs::create_dir_all(blob.parent().unwrap()).unwrap();
    std::fs::write(blob, &data).unwrap();
    for name in [
        "profiles.db",
        "messages.db",
        "profiles-idx.db",
        "deny.db",
        "abuse.db",
        "media.db",
    ] {
        let sql = std::fs::read_to_string(fixture.join(format!("{name}.sql"))).unwrap();
        Connection::open(dir.path().join(name))
            .unwrap()
            .execute_batch(&sql)
            .unwrap();
    }

    let store = BootstrapStore::open(
        &dir.path().join("profiles.db"),
        &dir.path().join("messages.db"),
    )
    .unwrap();
    check_published_profiles_and_mail(&store, &fixture);
    check_published_media(dir.path(), data, &hash);
    check_published_deny(dir.path());
    check_published_search(dir.path(), &fixture);
    AbuseStore::open(dir.path()).unwrap();
}

fn check_published_profiles_and_mail(store: &BootstrapStore, fixture: &Path) {
    use dyapp_identity::Domain;

    let encoded = fixture_sql_record(fixture, "profiles.db", "SELECT `record` FROM `profiles`");
    let profiles = store.list_profiles(0, 2).unwrap();
    let [profile] = profiles.as_slice() else {
        panic!("expected exactly one published fixture profile");
    };
    assert_eq!(profile.encode_to_vec(), encoded);
    dyapp_profile::verify_historical(profile).unwrap();
    let mailbox = [8; 32];
    assert_eq!(
        store.mailboxes_after_at(&[], 2, 0).unwrap(),
        [mailbox.to_vec()]
    );
    let (envelopes, more) = store.fetch_envelopes(&mailbox, 2, 1024).unwrap();
    let [envelope] = envelopes.as_slice() else {
        panic!("expected exactly one published fixture envelope");
    };
    assert!(!more);
    assert_eq!(
        envelope.encode_to_vec(),
        fixture_sql_record(fixture, "messages.db", "SELECT `record` FROM `envelopes`")
    );
    envelope.verify(Domain::Envelope).unwrap();
    let payload = dyapp_p2p_net::proto::Envelope::decode(envelope.payload.as_slice()).unwrap();
    assert_eq!(payload.ciphertext, b"release migration envelope");
}

fn check_published_media(dir: &Path, data: Vec<u8>, hash: &[u8; 32]) {
    use crate::media::MediaStore;
    use dyapp_identity::Domain;

    let media = MediaStore::open(dir).unwrap();
    let keeps = media.keeps_after("", 2).unwrap();
    let [(owner, record)] = keeps.as_slice() else {
        panic!("expected exactly one published fixture media keep");
    };
    assert_eq!(&record.verify(Domain::MediaKeep).unwrap(), owner);
    assert_eq!(media.get(hash).unwrap(), Some(data));
}

fn check_published_deny(dir: &Path) {
    use crate::deny::DenyStore;

    let deny = DenyStore::open(&dir.join("deny.db")).unwrap();
    let entries = deny.list().unwrap();
    let [(entry, note, _)] = entries.as_slice() else {
        panic!("expected exactly one published fixture deny entry");
    };
    assert_eq!(entry, "203.0.113.0/24");
    assert_eq!(note, "migration-fixture");
}

fn check_published_search(dir: &Path, fixture: &Path) {
    use crate::{config::Search, search::SearchIndex};

    let search_path = dir.join("profiles-idx.db");
    let _search = SearchIndex::open(&search_path, &Search::default()).unwrap();
    let query = "SELECT `record` FROM `record`";
    let search_record = fixture_record(dir, "profiles-idx.db", query);
    assert_eq!(
        search_record,
        fixture_sql_record(fixture, "profiles-idx.db", query)
    );
    let signed = SignedRecord::decode(search_record.as_slice()).unwrap();
    let profile = dyapp_profile::verify_search(&signed).unwrap().profile;
    assert_eq!(profile.country, "DE");
    assert_eq!(profile.place, "2950159");
    let index_db = Connection::open(search_path).unwrap();
    let count: i64 = index_db
        .query_row(
            "SELECT `n` FROM `place_count` WHERE `country` = ? AND `place` = ?",
            params![profile.country, profile.place],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 1);
}

fn fixture_sql_record(directory: &Path, name: &str, query: &str) -> Vec<u8> {
    let source = Connection::open_in_memory().unwrap();
    let sql = std::fs::read_to_string(directory.join(format!("{name}.sql"))).unwrap();
    source.execute_batch(&sql).unwrap();
    source.query_row(query, [], |row| row.get(0)).unwrap()
}

fn fixture_record(directory: &Path, file: &str, query: &str) -> Vec<u8> {
    let db = Connection::open_with_flags(
        directory.join(file),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    db.query_row(query, [], |row| row.get(0)).unwrap()
}

#[test]
fn released_profile_store_retries_partial_initialization() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let profiles = test_dir.path().join("profiles.db");
    let messages = test_dir.path().join("messages.db");
    let owner = Identity::try_generate().unwrap();
    let peer = owner.peer_id();
    let signed = Profile {
        version: 1,
        ..Profile::default()
    }
    .sign(&owner);
    let encoded = signed.encode_to_vec();
    let db = Connection::open(&profiles).unwrap();
    // v0.0.1 (83d448678) DDL prefix: interruption before creating profiles_seen.
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS `profiles` (
             `peer_id` TEXT PRIMARY KEY,
             `record` BLOB NOT NULL,
             `live` INTEGER NOT NULL,
             `last_seen` INTEGER NOT NULL
         );",
    )
    .unwrap();
    db.execute(
        "INSERT INTO `profiles` (`peer_id`, `record`, `live`, `last_seen`)
         VALUES (?, ?, ?, ?)",
        rusqlite::params![peer, encoded, 1, 42],
    )
    .unwrap();
    drop(db);

    let store = BootstrapStore::open(&profiles, &messages).unwrap();
    let restored = store.get_profile(&peer).unwrap().unwrap();
    assert_eq!(restored.encode_to_vec(), encoded);
    let verified = dyapp_profile::verify_historical(&restored).unwrap();
    assert_eq!(verified.peer_id, peer);
    assert_eq!(verified.profile.version, 1);
    assert_eq!(store.profile_last_seen(&peer).unwrap(), Some(42));
    let db = Connection::open(&profiles).unwrap();
    for (sql, expected) in [
        ("SELECT COUNT(*) FROM `profiles`", 1),
        (
            "SELECT COUNT(*) FROM `sqlite_schema` WHERE `type` = 'index'
             AND `name` = 'profiles_seen'",
            1,
        ),
    ] {
        let count: i64 = db.query_row(sql, [], |row| row.get(0)).unwrap();
        assert_eq!(count, expected, "{sql}");
    }
}

const RELEASED_MAILBOX_DDL: &str = "CREATE TABLE IF NOT EXISTS `envelopes` (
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
         );";

#[test]
fn released_mailbox_store_retries_partial_initialization() {
    use dyapp_identity::Domain;
    use dyapp_p2p_net::proto::Envelope;

    let dir = dyapp_test_support::test_dir().unwrap();
    let profiles = dir.path().join("profiles.db");
    let messages = dir.path().join("messages.db");
    let owner = Identity::from_secret(&[7; 32]);
    let envelope = Envelope {
        id: vec![1; 16],
        mailbox: vec![2; 32],
        ciphertext: vec![3],
        ..Envelope::default()
    };
    let encoded = owner
        .sign(Domain::Envelope, envelope.encode_to_vec())
        .encode_to_vec();
    let db = Connection::open(&messages).unwrap();
    // v0.0.1 (83d448678) DDL prefix: interruption before creating envelope indexes.
    db.execute_batch(RELEASED_MAILBOX_DDL).unwrap();
    let size = i64::try_from(encoded.len()).unwrap();
    db.execute(
        "INSERT INTO `envelopes` (`mailbox`, `id`, `record`, `size`, `expires_at`)
         VALUES (?, ?, ?, ?, ?)",
        rusqlite::params![envelope.mailbox, envelope.id, encoded, size, 42],
    )
    .unwrap();
    drop(db);

    let store = BootstrapStore::open(&profiles, &messages).unwrap();
    let (records, more) = store.fetch_envelopes(&envelope.mailbox, 2, 1024).unwrap();
    let [restored] = records.as_slice() else {
        panic!("expected one restored envelope, got {}", records.len());
    };
    assert!(!more);
    assert_eq!(restored.encode_to_vec(), encoded);
    assert_eq!(restored.verify(Domain::Envelope).unwrap(), owner.peer_id());
    let index_count: i64 = Connection::open(&messages)
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM `sqlite_schema` WHERE `type` = 'index'
             AND `name` IN ('envelopes_expiry', 'envelopes_class')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(index_count, 2);
}
