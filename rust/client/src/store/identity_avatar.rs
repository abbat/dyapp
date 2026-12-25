//! One sealed profile thumbnail beside each identity store for local identity pickers.

use super::profile_photos::{fits, MAX_THUMBNAIL_BYTES};
use crate::attachment;
use dyapp_identity::sha256;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

const FILE: &str = "identity-avatar";
const KEY_LABEL: &[u8] = b"dyapp-identity-avatar-v1";
const HASH_BYTES: usize = 32;
const MAX_FILE_BYTES: usize = HASH_BYTES + MAX_THUMBNAIL_BYTES + 1024;

fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

fn file_key(seal_key: &[u8; 32], hash: &[u8; 32]) -> [u8; 32] {
    sha256(&[KEY_LABEL, seal_key, hash].concat())
}

/// Removes the cached thumbnail. A missing cache is already invalidated.
///
/// # Errors
///
/// Returns an error when the existing cache cannot be removed.
pub fn invalidate(dir: &Path) -> io::Result<()> {
    match fs::remove_file(path(dir)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

/// Replaces the cached thumbnail with an authenticated sealed copy.
///
/// # Errors
///
/// Returns an error for invalid plaintext, unavailable randomness, or a failed atomic write.
pub fn write(dir: &Path, seal_key: &[u8; 32], hash: &[u8; 32], plaintext: &[u8]) -> io::Result<()> {
    if !fits(plaintext, MAX_THUMBNAIL_BYTES) || sha256(plaintext) != *hash {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid identity avatar",
        ));
    }
    let sealed =
        attachment::encrypt(&file_key(seal_key, hash), plaintext).map_err(io::Error::other)?;
    let mut random = [0; 16];
    getrandom::fill(&mut random).map_err(|_| io::Error::other("no OS randomness"))?;
    let pending = dir.join(format!(
        ".identity-avatar-{}.pending",
        dyapp_identity::hex(&random)
    ));
    let published = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&pending)?;
        file.write_all(hash)?;
        file.write_all(&sealed)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&pending, path(dir))
    })();
    if published.is_err() {
        let _ = fs::remove_file(pending);
    }
    published
}

/// Reads and authenticates the cached thumbnail. Missing or invalid files return `None`.
#[must_use]
pub fn read(dir: &Path, seal_key: &[u8; 32]) -> Option<Vec<u8>> {
    let path = path(dir);
    let mut bytes = Vec::new();
    File::open(&path)
        .ok()?
        .take((MAX_FILE_BYTES as u64).saturating_add(1))
        .read_to_end(&mut bytes)
        .ok()?;
    let opened = (|| {
        if bytes.len() > MAX_FILE_BYTES || bytes.len() <= HASH_BYTES {
            return None;
        }
        let (hash_bytes, sealed) = bytes.split_at(HASH_BYTES);
        let hash: [u8; 32] = hash_bytes.try_into().ok()?;
        let plaintext = attachment::decrypt(&file_key(seal_key, &hash), sealed).ok()?;
        if !fits(&plaintext, MAX_THUMBNAIL_BYTES) || sha256(&plaintext) != hash {
            return None;
        }
        Some(plaintext)
    })();
    if opened.is_none() {
        let _ = fs::remove_file(path);
    }
    opened
}

#[cfg(test)]
mod tests {
    use super::{invalidate, read, write};
    use dyapp_identity::sha256;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn directory() -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "dyapp-identity-avatar-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        path
    }

    #[test]
    fn sealed_avatar_round_trips_and_invalidates() {
        let dir = directory();
        let seal = [7; 32];
        let photo = [0xff, 0xd8, 0xff, 9];
        let hash = sha256(&photo);
        write(&dir, &seal, &hash, &photo).unwrap();
        assert_ne!(fs::read(dir.join("identity-avatar")).unwrap(), photo);
        assert_eq!(read(&dir, &seal).unwrap(), photo);
        invalidate(&dir).unwrap();
        assert_eq!(read(&dir, &seal), None);
        invalidate(&dir).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn foreign_or_torn_avatar_is_removed() {
        let dir = directory();
        let path = dir.join("identity-avatar");
        let photo = [0xff, 0xd8, 0xff, 9];
        write(&dir, &[7; 32], &sha256(&photo), &photo).unwrap();
        assert_eq!(read(&dir, &[8; 32]), None);
        assert!(!path.exists());
        fs::write(&path, b"torn").unwrap();
        assert_eq!(read(&dir, &[7; 32]), None);
        assert!(!path.exists());
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn invalid_plaintext_is_not_cached() {
        let dir = directory();
        let photo = [0xff, 0xd8, 0xff, 9];
        assert!(write(&dir, &[7; 32], &[0; 32], &photo).is_err());
        assert!(write(&dir, &[7; 32], &sha256(&photo), b"not a jpeg").is_err());
        assert!(!dir.join("identity-avatar").exists());
        fs::remove_dir(dir).unwrap();
    }
}
