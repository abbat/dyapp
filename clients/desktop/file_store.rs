use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;

use dyapp_identity::Identity;

const SETTINGS_LIMIT: u64 = 64 * 1024;

/// Bound shell settings before handing them to the JSON decoder.
pub(crate) fn read_settings(path: &Path) -> io::Result<Vec<u8>> {
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Settings path is not a regular file",
        ));
    }
    let file = fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Settings file is not a regular file",
        ));
    }
    let mut bytes = Vec::new();
    file.take(SETTINGS_LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > SETTINGS_LIMIT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Settings file is too large",
        ));
    }
    Ok(bytes)
}
use zeroize::Zeroizing;

#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub fn save(path: &Path, identity: &Identity) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or("Identity file has no parent directory")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(path).map_err(|e| e.to_string())?;
    file.write_all(&*identity.secret())
        .map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())?;
    Ok(())
}

#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub fn load(path: &Path) -> Result<Identity, String> {
    let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !metadata.is_file() {
        return Err("Identity path is not a regular file".into());
    }
    #[cfg(unix)]
    if metadata.permissions().mode() & 0o077 != 0 {
        return Err("Identity file is accessible to other users".into());
    }
    let file = OpenOptions::new()
        .read(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    let mut bytes = Zeroizing::new(Vec::with_capacity(33));
    file.take(33)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() != 32 {
        return Err("Invalid identity file length".into());
    }
    let mut secret = Zeroizing::new([0_u8; 32]);
    secret.copy_from_slice(&bytes);
    Ok(Identity::from_secret(&secret))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn shell_settings_reject_a_file_one_byte_over_the_limit() {
        let dir = temp_dir();
        assert_eq!(
            read_settings(&dir).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        let path = dir.join("settings.json");
        assert_eq!(
            read_settings(&path).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
        let mut bytes = vec![b' '; 64 * 1024];
        fs::write(&path, &bytes).unwrap();
        assert_eq!(read_settings(&path).unwrap(), bytes);
        bytes.push(b' ');
        fs::write(&path, &bytes).unwrap();
        assert_eq!(
            read_settings(&path).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }

    fn temp_dir() -> std::path::PathBuf {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let sequence = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "dyapp-file-test-{}-{nonce}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&dir).unwrap();
        dir
    }

    #[test]
    fn round_trip_never_overwrites_and_rejects_corruption() {
        let dir = temp_dir();
        let path = dir.join("identity.key");
        let identity = Identity::try_generate().unwrap();
        save(&path, &identity).unwrap();
        assert_eq!(load(&path).unwrap().peer_id(), identity.peer_id());
        assert!(save(&path, &Identity::try_generate().unwrap()).is_err());
        assert_eq!(load(&path).unwrap().peer_id(), identity.peer_id());
        #[cfg(unix)]
        {
            fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
            assert!(load(&path).is_err());
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        }
        fs::write(&path, b"corrupt").unwrap();
        assert!(load(&path).is_err());
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
