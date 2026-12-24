//! Advance cooldown only with the current job's exact durable response outbox.
use super::{time, PackResponseJob, COOLDOWN_MS};
use crate::chat::pack_control::PackAnswer;
use crate::store::outbox::RESPONSE_WRITE_KEY;
use crate::store::{sticker_packs, Error, Store};
use crate::PreparedEnvelope;
use rusqlite::{params, OptionalExtension, Transaction, TransactionBehavior};

fn last_answered(tx: &Transaction<'_>, job: &PackResponseJob) -> Result<Option<i64>, Error> {
    tx.query_row(
        "SELECT `last_answered_ms` FROM `sticker_pack_responses`
         WHERE `peer_id` = ?1 AND `pack_id` = ?2 AND `pending_group` = ?3 AND `job_token` = ?4",
        params![
            &job.peer,
            job.pack_id.as_slice(),
            &job.group,
            job.token.as_slice()
        ],
        |row| row.get(0),
    )
    .optional()?
    .ok_or(Error::InboxConflict)
}

fn stage_response_writes(
    tx: &Transaction<'_>,
    sealed: &[u8],
    job: &PackResponseJob,
    writes: &[PreparedEnvelope],
) -> Result<(), Error> {
    super::super::stage_outbox(tx, sealed, writes, &job.group)?;
    for write in writes {
        let changed = tx.execute(
            "INSERT INTO `settings` (`key`, `format_version`, `value`)
             VALUES (?1 || hex(?2) || hex(?3), 1, ?4)
             ON CONFLICT (`key`) DO UPDATE SET `value` = `excluded`.`value`
             WHERE `settings`.`format_version` = 1 AND `settings`.`value` = `excluded`.`value`",
            params![
                RESPONSE_WRITE_KEY,
                write.mailbox().as_slice(),
                write.id().as_slice(),
                job.peer.as_bytes()
            ],
        )?;
        if changed != 1 {
            return Err(Error::OutboxConflict);
        }
    }
    Ok(())
}

impl Store {
    /// Revoke this peer's historical sticker sharing permission and unsent answers.
    ///
    /// Callers must serialize this operation with the active session's delivery.
    /// Accepted writes and the daily response cooldown are retained.
    ///
    /// # Errors
    ///
    /// Returns an error for an empty or self target or a database failure.
    pub fn forget_shared_sticker_packs(&mut self, peer: &str) -> Result<(), Error> {
        if peer.is_empty() || peer == self.owner_peer_id {
            return Err(Error::InboxConflict);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute(
            "DELETE FROM `sticker_shared_packs` WHERE `peer_id` = ?1",
            [peer],
        )?;
        tx.execute(
            "DELETE FROM `sticker_pack_responses` WHERE `peer_id` = ?1 AND `last_answered_ms` IS NULL",
            [peer],
        )?;
        tx.execute(
            "UPDATE `sticker_pack_responses` SET `pending_group` = NULL, `job_token` = NULL,
             `retry_at_ms` = 0, `attempts` = 0 WHERE `peer_id` = ?1 AND `job_token` IS NOT NULL",
            [peer],
        )?;
        tx.execute(
            "DELETE FROM `outbox` WHERE `accepted_at_ms` IS NULL
             AND (`mailbox`, `envelope_id`) IN (
                 SELECT unhex(substr(`key`, length(?1) + 1, 64)),
                        unhex(substr(`key`, length(?1) + 65, 32))
                 FROM `settings` WHERE `key` GLOB ?1 || '*' AND `format_version` = 1 AND `value` = ?2
             )",
            params![RESPONSE_WRITE_KEY, peer.as_bytes()],
        )?;
        tx.execute(
            "DELETE FROM `settings` WHERE `key` GLOB ?1 || '*' AND `format_version` = 1 AND `value` = ?2",
            params![RESPONSE_WRITE_KEY, peer.as_bytes()],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Commit one current response generation and its rolling daily cooldown with exact writes.
    /// Recheck saved-file presence under the pack writer lock: Remove may run during upload.
    ///
    /// # Errors
    ///
    /// Returns an error if the answer, writes, time, authorization, or job generation
    /// is invalid, cooldown has not elapsed, the saved pack is unavailable, outbox
    /// state conflicts, or database access or transaction commit fails.
    pub fn stage_sticker_pack_response(
        &mut self,
        sealed: &[u8],
        writes: &[PreparedEnvelope],
        job: &PackResponseJob,
        answer: &PackAnswer,
        now_ms: u64,
    ) -> Result<(), Error> {
        answer.encode().map_err(|_| Error::InboxConflict)?;
        if answer.pack_id != job.pack_id || writes.is_empty() {
            return Err(Error::InboxConflict);
        }
        let now = time(now_ms)?;
        let owner = self.owner_peer_id.clone();
        let directory =
            sticker_packs::directory(self).map_err(|_| Error::StickerPackUnavailable)?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        super::super::ready(&tx, &owner, &job.group, &job.peer)?;
        let shared: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM `sticker_shared_packs` WHERE `peer_id` = ?1 AND `pack_id` = ?2)",
            params![&job.peer, job.pack_id.as_slice()], |row| row.get(0))?;
        if !shared {
            return Err(Error::InboxConflict);
        }
        let previous = last_answered(&tx, job)?;
        if previous.is_some_and(|last| now.saturating_sub(last) < COOLDOWN_MS) {
            return Err(Error::ClockRange);
        }
        if !sticker_packs::valid_directory(&directory).map_err(|_| Error::StickerPackUnavailable)? {
            return Err(Error::StickerPackUnavailable);
        }
        let metadata = std::fs::symlink_metadata(directory.join(sticker_packs::hex(&job.pack_id)))
            .map_err(|_| Error::StickerPackUnavailable)?;
        if !metadata.is_file() || metadata.is_symlink() {
            return Err(Error::StickerPackUnavailable);
        }
        stage_response_writes(&tx, sealed, job, writes)?;
        tx.execute(
            "UPDATE `sticker_pack_responses` SET `last_answered_ms` = ?5,
             `pending_group` = NULL, `job_token` = NULL, `retry_at_ms` = 0, `attempts` = 0
             WHERE `peer_id` = ?1 AND `pack_id` = ?2 AND `pending_group` = ?3 AND `job_token` = ?4",
            params![
                &job.peer,
                job.pack_id.as_slice(),
                &job.group,
                job.token.as_slice(),
                now
            ],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Retire a job for an unavailable saved pack without pretending a response was sent.
    ///
    /// # Errors
    ///
    /// Returns an error if updating the matching response generation fails.
    pub fn retire_sticker_pack_response(&self, job: &PackResponseJob) -> Result<bool, Error> {
        Ok(self.db.execute(
            "UPDATE `sticker_pack_responses` SET `pending_group` = NULL, `job_token` = NULL,
             `retry_at_ms` = 0, `attempts` = 0
             WHERE `peer_id` = ?1 AND `pack_id` = ?2 AND `pending_group` = ?3 AND `job_token` = ?4",
            params![
                &job.peer,
                job.pack_id.as_slice(),
                &job.group,
                job.token.as_slice()
            ],
        )? == 1)
    }
}

#[cfg(test)]
mod tests;
