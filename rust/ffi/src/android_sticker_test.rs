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
