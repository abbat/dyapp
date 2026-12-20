use super::{collect_bounded, Error, Store, MAX_VALUE_BYTES, VERSION};
use dyapp_identity::Identity;
use rusqlite::Connection;
use std::path::Path;

fn write_limit_probe(path: &Path, value_bytes: usize) {
    let db = Connection::open(path).unwrap();
    db.execute_batch("CREATE TABLE `limit_probe` (`id` INTEGER PRIMARY KEY, `value` BLOB)")
        .unwrap();
    for (id, value) in [(1, value_bytes), (3, value_bytes + 1)] {
        db.execute(
            "INSERT INTO `limit_probe` (`id`, `value`) VALUES (?1, ?2)",
            rusqlite::params![id, vec![7_u8; value]],
        )
        .unwrap();
    }
    for (id, value) in [(2, value_bytes), (4, value_bytes + 1)] {
        db.execute(
            "INSERT INTO `limit_probe` (`id`, `value`) VALUES (?1, ?2)",
            rusqlite::params![id, "x".repeat(value)],
        )
        .unwrap();
    }
}

#[test]
fn sqlite_values_accept_the_limit_and_reject_one_byte_more() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let path = test_dir.path().join("client-1.db");
    let identity = Identity::try_generate().unwrap();
    drop(Store::open(&path, &identity).unwrap());
    let value_bytes = usize::try_from(MAX_VALUE_BYTES).unwrap();
    write_limit_probe(&path, value_bytes);
    let store = Store::open(&path, &identity).unwrap();
    let blob: Vec<u8> = store
        .db
        .query_row(
            "SELECT `value` FROM `limit_probe` WHERE `id` = 1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let text: String = store
        .db
        .query_row(
            "SELECT `value` FROM `limit_probe` WHERE `id` = 2",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(blob.len(), value_bytes);
    assert_eq!(text.len(), value_bytes);
    assert!(store
        .db
        .query_row(
            "SELECT `value` FROM `limit_probe` WHERE `id` = 3",
            [],
            |row| row.get::<_, Vec<u8>>(0),
        )
        .is_err());
    assert!(store
        .db
        .query_row(
            "SELECT `value` FROM `limit_probe` WHERE `id` = 4",
            [],
            |row| row.get::<_, String>(0),
        )
        .is_err());
}

#[test]
fn bounded_collection_accepts_the_limit_and_rejects_one_row_more() {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE `entries` (`value` INTEGER)")
        .unwrap();
    for value in 0..3 {
        db.execute("INSERT INTO `entries` (`value`) VALUES (?1)", [value])
            .unwrap();
    }
    let mut query = db
        .prepare("SELECT `value` FROM `entries` ORDER BY `value`")
        .unwrap();
    assert!(matches!(
        collect_bounded(query.query_map([], |row| row.get::<_, i64>(0)).unwrap(), 2),
        Err(Error::ResultTooLarge(2))
    ));
    let values = collect_bounded(
        query
            .query_map([], |row| row.get::<_, i64>(0))
            .unwrap()
            .take(2),
        2,
    )
    .unwrap();
    assert_eq!(values, [0, 1]);
}

#[test]
fn binds_database_to_one_identity_across_reopens() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let path = test_dir.path().join("client-1.db");
    let alice = Identity::try_generate().unwrap();
    let bob = Identity::try_generate().unwrap();
    let store = Store::open(&path, &alice).unwrap();
    drop(store);
    assert!(matches!(
        Store::open(&path, &bob),
        Err(Error::WrongIdentity)
    ));
    drop(Store::open(&path, &alice).unwrap());
}

fn released_client_database(path: &Path, owner: &Identity) -> crate::PreparedEnvelope {
    let db = Connection::open(path).unwrap();
    db.execute_batch(include_str!("fixtures/v0.0.1.sql"))
        .unwrap();
    db.execute(
        "INSERT INTO `profile_binding` (`slot`, `peer_id`) VALUES (1, ?1)",
        [owner.peer_id()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO `settings` (`key`, `format_version`, `value`) VALUES (?1, 1, ?2)",
        rusqlite::params!["send_profile_views", [1_u8]],
    )
    .unwrap();
    let write = crate::prepare_put(&[7; 32], vec![5]).unwrap();
    db.execute(
        "INSERT INTO `outbox` (`mailbox`, `envelope_id`, `signed_envelope`, `retry_at_ms`, `attempts`)
         VALUES (?1, ?2, ?3, 0, 0)",
        rusqlite::params![write.mailbox(), write.id(), write.as_bytes()],
    )
    .unwrap();
    write
}

#[test]
fn reopens_released_client_store_with_owner_and_data_intact() {
    let directory = dyapp_test_support::test_dir().unwrap();
    let path = directory.path().join("released.db");
    let owner = Identity::try_generate().unwrap();
    let stranger = Identity::try_generate().unwrap();
    let write = released_client_database(&path, &owner);

    assert!(matches!(
        Store::open_existing(&path, &stranger),
        Err(Error::WrongIdentity)
    ));
    let store = Store::open_existing(&path, &owner).unwrap();
    assert!(store.send_profile_views().unwrap());
    assert_eq!(
        store
            .db
            .query_row("SELECT COUNT(*) FROM `settings`", [], |row| row
                .get::<_, i64>(0))
            .unwrap(),
        1
    );
    let queued = store.due_outbound(0).unwrap();
    assert_eq!(queued.len(), 1);
    assert_eq!(queued[0].as_bytes(), write.as_bytes());
    let version: i64 = store
        .db
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 1);
}

#[test]
fn refuses_future_client_store_without_writing() {
    let directory = dyapp_test_support::test_dir().unwrap();
    let path = directory.path().join("future.db");
    let owner = Identity::try_generate().unwrap();
    released_client_database(&path, &owner);
    let db = Connection::open(&path).unwrap();
    db.pragma_update(None, "user_version", VERSION + 1).unwrap();
    drop(db);
    let before = std::fs::read(&path).unwrap();
    assert!(matches!(
        Store::open_existing(&path, &owner),
        Err(Error::FutureVersion(v)) if v == VERSION + 1
    ));
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn refuses_future_and_unknown_schemas_without_replacing_them() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let path = test_dir.path().join("client-1.db");
    let alice = Identity::try_generate().unwrap();
    drop(Store::open(&path, &alice).unwrap());
    let db = Connection::open(&path).unwrap();
    db.pragma_update(None, "user_version", VERSION + 1).unwrap();
    drop(db);
    assert!(matches!(
        Store::open(&path, &alice),
        Err(Error::FutureVersion(v)) if v == VERSION + 1
    ));

    let unknown = test_dir.path().join("client-2.db");
    let db = Connection::open(&unknown).unwrap();
    db.execute_batch("CREATE TABLE `unknown` (`value` INTEGER)")
        .unwrap();
    drop(db);
    assert!(matches!(
        Store::open(&unknown, &alice),
        Err(Error::Unversioned)
    ));
}

#[test]
fn refuses_relative_path_and_corrupt_database() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let alice = Identity::try_generate().unwrap();
    assert!(matches!(
        Store::open(std::path::Path::new("client.db"), &alice),
        Err(Error::RelativePath)
    ));
    let path = test_dir.path().join("client-1.db");
    std::fs::write(&path, b"not a SQLite database").unwrap();
    assert!(matches!(Store::open(&path, &alice), Err(Error::Sql(_))));
}

#[test]
fn privacy_settings_survive_restart_without_crossing_profiles() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let path = test_dir.path().join("client-1.db");
    let alice = Identity::try_generate().unwrap();
    let store = Store::open(&path, &alice).unwrap();
    assert!(!store.send_profile_views().unwrap());
    assert!(store.send_typing().unwrap());
    assert!(store.notifications().unwrap());
    store.set_send_profile_views(true).unwrap();
    store.set_send_typing(false).unwrap();
    store.set_notifications(false).unwrap();
    drop(store);
    let store = Store::open(&path, &alice).unwrap();
    assert!(store.send_profile_views().unwrap());
    assert!(!store.send_typing().unwrap());
    assert!(!store.notifications().unwrap());
    store.set_send_profile_views(false).unwrap();
    drop(store);
    assert!(!Store::open(&path, &alice)
        .unwrap()
        .send_profile_views()
        .unwrap());
    let other = Store::open(
        &test_dir.path().join("client-2.db"),
        &Identity::try_generate().unwrap(),
    )
    .unwrap();
    assert!(!other.send_profile_views().unwrap());
    assert!(other.send_typing().unwrap());
    assert!(other.notifications().unwrap());
}
