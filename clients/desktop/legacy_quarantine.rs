use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const OWNED: &[&str] = &[
    "identity.key",
    "identity.key.tmp",
    "identity-storage",
    "identity-storage.tmp",
    "device.key",
    "device.key.tmp",
    "seal.key",
    "seal.key.tmp",
    "chat-state.key",
    "chat-state.key.tmp",
    "state",
    "state.tmp",
    "storage-mode",
    "storage-mode.tmp",
    "network",
    "network.tmp",
    "network-draft",
    "network-draft.tmp",
    "chat.lock",
    "client.db",
    "client.db-wal",
    "client.db-shm",
    "client.db-journal",
    "profile-draft.json",
    "profile-draft.json.bak",
    "profile-draft.json.new",
    "identity-avatar",
    "active-profile",
    "originals",
    "sticker-packs",
];

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Proof {
    pub root: PathBuf,
    pub owner: String,
    pub device: String,
    pub digest: [u8; 32],
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct Journal {
    proof: Proof,
    completed: BTreeSet<String>,
}

fn directory(root: &Path) -> PathBuf {
    root.join("profiles").join(".legacy-revocation")
}

fn journal_path(root: &Path) -> PathBuf {
    directory(root).join("journal.json")
}

fn read_journal(root: &Path) -> Result<Option<Journal>, String> {
    let path = journal_path(root);
    if !path.exists() {
        let backup = path.with_extension("json.bak");
        if backup.exists() {
            fs::rename(backup, &path).map_err(|error| error.to_string())?;
        }
    }
    match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|error| format!("legacy revocation journal: {error}")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

pub(crate) fn pending_proof(root: &Path) -> Result<Option<Proof>, String> {
    let Some(journal) = read_journal(root)? else {
        return Ok(None);
    };
    if journal.proof.root != root {
        return Err("legacy revocation root changed".into());
    }
    Ok(Some(journal.proof))
}

fn write_journal(root: &Path, journal: &Journal) -> Result<(), String> {
    let parent = directory(root);
    fs::create_dir_all(&parent).map_err(|error| error.to_string())?;
    let temporary = parent.join("journal.json.tmp");
    fs::write(
        &temporary,
        serde_json::to_vec(journal).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    let destination = journal_path(root);
    let backup = parent.join("journal.json.bak");
    if destination.exists() {
        fs::rename(&destination, &backup).map_err(|error| error.to_string())?;
    }
    match fs::rename(temporary, &destination) {
        Ok(()) => {
            if backup.exists() {
                fs::remove_file(backup).map_err(|error| error.to_string())?;
            }
            Ok(())
        }
        Err(error) => {
            if backup.exists() {
                let _ = fs::rename(backup, &destination);
            }
            Err(error.to_string())
        }
    }
}

fn check_directory(path: &Path) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    if metadata.is_dir() && !metadata.file_type().is_symlink() {
        Ok(())
    } else {
        Err("legacy revocation path is not a real directory".into())
    }
}

fn hex(name: &str, length: usize) -> bool {
    name.len() == length
        && name
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn pending_name(name: &str) -> bool {
    name.strip_prefix(".identity-avatar-")
        .and_then(|value| value.strip_suffix(".pending"))
        .is_some_and(|value| hex(value, 32))
}

fn validate_media(path: &Path, stickers: bool) -> Result<(), String> {
    for entry in fs::read_dir(path).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let name = entry.file_name();
        let name = name.to_str().ok_or("legacy media name is not Unicode")?;
        let pending = stickers
            && name
                .strip_prefix('.')
                .and_then(|value| value.strip_suffix(".pending"))
                .is_some_and(|value| hex(value, 32));
        if !(hex(name, 64) || pending) || !entry.file_type().map_err(|e| e.to_string())?.is_file() {
            return Err("legacy media contains an unexpected entry".into());
        }
    }
    Ok(())
}

fn validate_entry(root: &Path, name: &str, journal: &Journal) -> Result<bool, String> {
    let destination = directory(root).join(name);
    if journal.completed.contains(name) {
        if root.join(name).exists() || !destination.exists() {
            return Err(format!(
                "legacy quarantined entry is missing or returned: {name}"
            ));
        }
        return Ok(false);
    }
    let source = root.join(name);
    let metadata = match fs::symlink_metadata(&source) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error.to_string()),
    };
    if metadata.file_type().is_symlink() || destination.exists() {
        return Err(format!(
            "legacy entry is unsafe or already quarantined: {name}"
        ));
    }
    if metadata.is_dir() {
        validate_media(&source, name == "sticker-packs")?;
    } else if !metadata.is_file() {
        return Err(format!("legacy entry has an unexpected type: {name}"));
    }
    Ok(true)
}

fn move_entry(root: &Path, name: &str, journal: &mut Journal) -> Result<(), String> {
    if !validate_entry(root, name, journal)? {
        return Ok(());
    }
    fs::rename(root.join(name), directory(root).join(name)).map_err(|error| error.to_string())?;
    journal.completed.insert(name.to_owned());
    write_journal(root, journal)
}

fn move_entries(root: &Path, journal: &mut Journal) -> Result<(), String> {
    let mut names = OWNED
        .iter()
        .map(|name| (*name).to_owned())
        .collect::<Vec<_>>();
    for entry in fs::read_dir(root).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let name = entry.file_name();
        let name = name.to_str().ok_or("legacy avatar name is not Unicode")?;
        if pending_name(name) {
            names.push(name.to_owned());
        }
    }
    for name in &names {
        validate_entry(root, name, journal)?;
    }
    for name in &names {
        move_entry(root, name, journal)?;
    }
    Ok(())
}

fn sync_directory(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    fs::File::open(path)
        .and_then(|file| file.sync_all())
        .map_err(|error| error.to_string())?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

pub(crate) fn quarantine(proof: &Proof) -> Result<(), String> {
    check_directory(&proof.root)?;
    let profiles = proof.root.join("profiles");
    if profiles.exists() {
        check_directory(&profiles)?;
    }
    let quarantine = directory(&proof.root);
    if quarantine.exists() {
        check_directory(&quarantine)?;
    }
    fs::create_dir_all(&quarantine).map_err(|error| error.to_string())?;
    let mut journal = match read_journal(&proof.root)? {
        Some(journal) if journal.proof == *proof => journal,
        Some(_) => return Err("legacy revocation proof changed".into()),
        None => Journal {
            proof: proof.clone(),
            completed: BTreeSet::new(),
        },
    };
    write_journal(&proof.root, &journal)?;
    move_entries(&proof.root, &mut journal)?;
    sync_directory(&directory(&proof.root))
}

#[cfg(test)]
mod tests {
    use super::*;
    use dyapp_identity::sha256;

    fn proof(root: &Path) -> Proof {
        Proof {
            root: root.to_path_buf(),
            owner: "owner".into(),
            device: "device".into(),
            digest: sha256(b"seal"),
        }
    }

    fn file(root: &Path, name: &str, contents: &[u8]) {
        if let Some(parent) = root.join(name).parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(root.join(name), contents).unwrap();
    }

    #[test]
    fn quarantine_preserves_unrelated_and_interrupted_state() {
        let temp = dyapp_test_support::test_dir().unwrap();
        let root = temp.path();
        file(root, "identity.key", b"identity");
        file(root, "client.db-wal", b"wal");
        file(root, "network", b"network");
        file(
            root,
            "originals/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            b"photo",
        );
        file(root, "node.json", b"node");
        file(root, "profiles/other/client.db", b"other");
        file(root, "manual-copy.txt", b"manual");
        let proof = proof(root);
        quarantine(&proof).unwrap();
        assert!(!root.join("identity.key").exists());
        assert!(directory(root).join("identity.key").exists());
        assert!(root.join("node.json").exists());
        assert!(root.join("profiles/other/client.db").exists());
        assert!(root.join("manual-copy.txt").exists());
        assert!(directory(root).join("client.db-wal").exists());
        assert!(directory(root).join("network").exists());

        file(root, "device.key", b"device");
        let mut journal = read_journal(root).unwrap().unwrap();
        journal.completed.insert("device.key".into());
        write_journal(root, &journal).unwrap();
        fs::rename(root.join("device.key"), directory(root).join("device.key")).unwrap();
        quarantine(&proof).unwrap();
        assert!(!root.join("device.key").exists());
        assert!(directory(root).join("device.key").exists());
    }

    #[test]
    fn changed_proof_and_symlink_are_rejected_without_moving_data() {
        let temp = dyapp_test_support::test_dir().unwrap();
        let root = temp.path();
        file(root, "identity.key", b"identity");
        file(root, "node.json", b"node");
        let mut other = proof(root);
        other.device = "other-device".into();
        quarantine(&proof(root)).unwrap();
        let error = quarantine(&other).unwrap_err();
        assert!(error.contains("proof changed"));
        file(root, "device.key", b"device");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("device.key", root.join("seal.key")).unwrap();
            let error = quarantine(&proof(root)).unwrap_err();
            assert!(error.contains("unsafe"));
            assert!(root.join("seal.key").exists());
            assert!(root.join("device.key").exists());
        }
    }

    #[test]
    fn pending_proof_binds_the_same_root() {
        let temp = dyapp_test_support::test_dir().unwrap();
        let root = temp.path();
        let proof = proof(root);
        assert!(pending_proof(root).unwrap().is_none());
        quarantine(&proof).unwrap();
        assert_eq!(pending_proof(root).unwrap(), Some(proof));
    }
}
