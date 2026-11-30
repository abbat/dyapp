//! Encoding of the reviewed profile and visibility before network dispatch.
use dyapp_profile::Profile;
use prost::Message;

use rusqlite::{params, OptionalExtension};

use super::{Error, Store};

const KEY: &str = "profile_publication_pending";

impl Store {
    /// Save the reviewed profile before dispatch. An existing job keeps ownership
    /// until it is reconciled or cancelled.
    ///
    /// # Errors
    /// Returns database errors.
    pub fn save_pending_profile_publication(
        &self,
        id: [u8; 16],
        profile: &Profile,
        hidden: bool,
    ) -> Result<bool, Error> {
        let inserted = self.db.execute(
            "INSERT INTO `settings` (`key`, `format_version`, `value`) VALUES (?1, 1, ?2)
             ON CONFLICT (`key`) DO NOTHING",
            params![KEY, encode(id, profile, hidden)],
        )?;
        Ok(inserted == 1)
    }

    /// Cancel only the matching job, even when two jobs review identical content.
    ///
    /// # Errors
    /// Returns database errors.
    pub fn cancel_pending_profile_publication(&self, id: [u8; 16]) -> Result<bool, Error> {
        let deleted = self.db.execute(
            "DELETE FROM `settings`
             WHERE `key` = ?1 AND `format_version` = 1 AND substr(`value`, 1, 16) = ?2",
            params![KEY, id.as_slice()],
        )?;
        Ok(deleted == 1)
    }

    /// Read the reviewed profile and visibility from the local identity database.
    ///
    /// # Errors
    /// Returns storage errors or rejects malformed or unsupported records.
    pub fn pending_profile_publication(&self) -> Result<Option<([u8; 16], Profile, bool)>, Error> {
        let row: Option<(i64, Vec<u8>)> = self
            .db
            .query_row(
                "SELECT `format_version`, `value` FROM `settings` WHERE `key` = ?1",
                [KEY],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        row.map(|(format, bytes)| {
            if format != 1 {
                return Err(Error::InvalidSetting);
            }
            decode(&bytes)
        })
        .transpose()
    }
}

fn encode(id: [u8; 16], profile: &Profile, hidden: bool) -> Vec<u8> {
    let mut bytes = id.to_vec();
    bytes.push(u8::from(hidden));
    bytes.extend(profile.encode_to_vec());
    bytes
}

fn decode(bytes: &[u8]) -> Result<([u8; 16], Profile, bool), Error> {
    let (id, bytes) = bytes
        .split_first_chunk::<16>()
        .ok_or(Error::InvalidSetting)?;
    let (hidden, body) = bytes.split_first().ok_or(Error::InvalidSetting)?;
    if *hidden > 1 {
        return Err(Error::InvalidSetting);
    }
    let profile = Profile::decode(body).map_err(|_| Error::InvalidSetting)?;
    Ok((*id, profile, *hidden != 0))
}
