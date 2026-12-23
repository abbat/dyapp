//! Fixed read-only observations for the Android native sticker permission fixture.
use crate::CoreError;
use rusqlite::{params, Connection, OpenFlags};

/// Whether the exact contact can request a pack and already has a response.
#[derive(uniffi::Record)]
pub struct AndroidTestStickerPair {
    /// A sharing record authorizes this contact and pack.
    pub allowed: bool,
    /// The owner staged a pack response to this contact.
    pub response: bool,
}

/// Exact envelope keys shared by the test sender's outbox and the owner's inbox.
#[derive(uniffi::Record)]
pub struct AndroidTestStickerEnvelope {
    /// Hex-encoded recipient mailbox.
    pub mailbox: String,
    /// Hex-encoded envelope ID.
    pub id: String,
}

fn open(database: &str) -> Result<Connection, CoreError> {
    Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(failed)
}

fn failed(error: impl std::fmt::Display) -> CoreError {
    CoreError::Failed(error.to_string())
}

/// Read the exact contact–pack permission and response from a disposable fixture database.
///
/// # Errors
/// Returns an error if the database cannot be opened or read.
#[uniffi::export]
#[expect(
    clippy::needless_pass_by_value,
    reason = "UniFFI lifts owned arguments"
)]
pub fn android_test_sticker_pair(
    database: String,
    peer: String,
    pack: Vec<u8>,
) -> Result<AndroidTestStickerPair, CoreError> {
    open(&database)?
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM `sticker_shared_packs`
                        WHERE `peer_id` = ?1 AND `pack_id` = ?2),
                    EXISTS(SELECT 1 FROM `sticker_pack_responses`
                        WHERE `peer_id` = ?1 AND `pack_id` = ?2)",
            params![peer, pack],
            |row| {
                Ok(AndroidTestStickerPair {
                    allowed: row.get(0)?,
                    response: row.get(1)?,
                })
            },
        )
        .map_err(failed)
}

/// Read staged envelope keys before and after the fixture requests the pack.
///
/// # Errors
/// Returns an error if the database cannot be opened or read.
#[uniffi::export]
#[expect(
    clippy::needless_pass_by_value,
    reason = "UniFFI lifts owned arguments"
)]
pub fn android_test_sticker_pending(
    database: String,
) -> Result<Vec<AndroidTestStickerEnvelope>, CoreError> {
    let connection = open(&database)?;
    let mut statement = connection
        .prepare(
            "SELECT hex(`mailbox`), hex(`envelope_id`) FROM `outbox` WHERE `accepted_at_ms` IS NULL",
        )
        .map_err(failed)?;
    let rows = statement
        .query_map([], |row| {
            Ok(AndroidTestStickerEnvelope {
                mailbox: row.get(0)?,
                id: row.get(1)?,
            })
        })
        .map_err(failed)?;
    rows.collect::<Result<_, _>>().map_err(failed)
}

/// Check whether the owner applied the exact authenticated request envelope.
///
/// # Errors
/// Returns an error if the database cannot be opened or read.
#[uniffi::export]
#[expect(
    clippy::needless_pass_by_value,
    reason = "UniFFI lifts owned arguments"
)]
pub fn android_test_sticker_received(
    database: String,
    envelope: AndroidTestStickerEnvelope,
) -> Result<bool, CoreError> {
    // InboxKind::StateChange records both accepted and refused authenticated pack requests.
    open(&database)?
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM `inbox`
                WHERE hex(`mailbox`) = ?1 AND hex(`envelope_id`) = ?2 AND `kind` = 2)",
            params![envelope.mailbox, envelope.id],
            |row| row.get(0),
        )
        .map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (dyapp_test_support::TestDir, String) {
        let dir = dyapp_test_support::test_dir().unwrap();
        let path = dir.path().join("fixture.db");
        Connection::open(&path)
            .unwrap()
            .execute_batch(
                "CREATE TABLE `sticker_shared_packs` (`peer_id` TEXT, `pack_id` BLOB);
                 CREATE TABLE `sticker_pack_responses` (`peer_id` TEXT, `pack_id` BLOB);
                 CREATE TABLE `outbox`
                     (`mailbox` BLOB, `envelope_id` BLOB, `accepted_at_ms` INTEGER);
                 CREATE TABLE `inbox` (`mailbox` BLOB, `envelope_id` BLOB, `kind` INTEGER);
                 INSERT INTO `sticker_shared_packs` VALUES ('peer', x'0102'), ('allowed', x'0102');
                 INSERT INTO `sticker_pack_responses` VALUES ('peer', x'0102');
                 INSERT INTO `outbox` VALUES
                     (x'0a0b', x'0304', NULL), (x'0a0b', x'0506', 7);
                 INSERT INTO `inbox` VALUES
                     (x'0a0b', x'0304', 2), (x'0a0b', x'0506', 1);",
            )
            .unwrap();
        let database = path.to_str().unwrap().to_owned();
        (dir, database)
    }

    fn envelope(id: &str) -> AndroidTestStickerEnvelope {
        AndroidTestStickerEnvelope {
            mailbox: "0A0B".into(),
            id: id.into(),
        }
    }

    #[test]
    fn sticker_pair_reads_exact_permission_and_response() {
        let (_dir, database) = fixture();
        let pair = android_test_sticker_pair(database.clone(), "peer".into(), vec![1, 2]).unwrap();
        assert!(pair.allowed);
        assert!(pair.response);
        let allowed =
            android_test_sticker_pair(database.clone(), "allowed".into(), vec![1, 2]).unwrap();
        assert!(allowed.allowed);
        assert!(!allowed.response);
        let missing = android_test_sticker_pair(database, "missing".into(), vec![1, 2]).unwrap();
        assert!(!missing.allowed);
        assert!(!missing.response);
    }

    #[test]
    fn sticker_pending_returns_only_the_exact_pending_envelope() {
        let (_dir, database) = fixture();
        let pending = android_test_sticker_pending(database).unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].mailbox, "0A0B");
        assert_eq!(pending[0].id, "0304");
    }

    #[test]
    fn sticker_received_requires_the_exact_state_change_envelope() {
        let (_dir, database) = fixture();
        assert!(android_test_sticker_received(database.clone(), envelope("0304")).unwrap());
        assert!(!android_test_sticker_received(database.clone(), envelope("0506")).unwrap());
        assert!(!android_test_sticker_received(database, envelope("FFFF")).unwrap());
    }

    #[test]
    fn sticker_fixture_queries_report_open_and_sql_errors() {
        let dir = dyapp_test_support::test_dir().unwrap();
        let missing = dir.path().join("missing").join("fixture.db");
        let missing = missing.to_str().unwrap().to_owned();
        assert!(android_test_sticker_pair(missing.clone(), "peer".into(), vec![1, 2]).is_err());
        assert!(android_test_sticker_pending(missing.clone()).is_err());
        assert!(android_test_sticker_received(missing, envelope("0304")).is_err());

        let (_dir, database) = fixture();
        Connection::open(&database)
            .unwrap()
            .execute_batch(
                "DROP TABLE `sticker_shared_packs`;
                 DROP TABLE `outbox`;
                 DROP TABLE `inbox`;",
            )
            .unwrap();
        assert!(android_test_sticker_pair(database.clone(), "peer".into(), vec![1, 2]).is_err());
        assert!(android_test_sticker_pending(database.clone()).is_err());
        assert!(android_test_sticker_received(database, envelope("0304")).is_err());
    }
}
