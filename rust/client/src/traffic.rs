use super::WIRE;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

/// Bytes occupied by the identity's database and its SQLite WAL and shared-memory files.
/// Returns `None` if the main database is absent or a present component cannot be measured.
#[must_use]
pub fn message_store_bytes(dir: &Path) -> Option<u64> {
    let length = |name| match fs::symlink_metadata(dir.join(name)) {
        Ok(meta) if meta.is_file() => Ok(Some(meta.len())),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        _ => Err(()),
    };
    let main = length("client.db").ok()??;
    let wal = length("client.db-wal").ok()?.unwrap_or(0);
    let shm = length("client.db-shm").ok()?.unwrap_or(0);
    Some(main.saturating_add(wal).saturating_add(shm))
}

/// `[in, out]` payload bytes of every client swarm since the first one started this process;
/// `None` before that. Excludes transport, encryption and gossip control traffic.
#[must_use]
pub fn traffic() -> Option<[u64; 2]> {
    let slots = WIRE.get()?.totals().0;
    let add = |a: u64, b: u64| a.saturating_add(b);
    let totals = slots
        .into_iter()
        .fold([0, 0], |[i, o], [a, b]| [add(i, a), add(o, b)]);
    Some(totals)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_store_size_counts_only_database_and_sqlite_siblings() {
        let dir = dyapp_test_support::test_dir().unwrap();
        let path = dir.path();
        fs::write(path.join("client.db-wal"), [0; 5]).unwrap();
        assert_eq!(message_store_bytes(path), None);

        fs::write(path.join("client.db"), [0; 9]).unwrap();
        fs::write(path.join("unrelated"), [0; 20]).unwrap();
        assert_eq!(message_store_bytes(path), Some(14));

        fs::create_dir(path.join("client.db-shm")).unwrap();
        assert_eq!(message_store_bytes(path), None);
    }
}
