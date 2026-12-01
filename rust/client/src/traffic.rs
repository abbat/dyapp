use super::WIRE;
use dyapp_p2p_net::WireBytes;
use std::collections::HashMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

static SLOT_COUNTERS: OnceLock<Mutex<HashMap<PathBuf, Arc<WireBytes>>>> = OnceLock::new();

pub(crate) fn slot_wire(slot: &Path) -> Arc<WireBytes> {
    SLOT_COUNTERS
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .entry(slot.to_path_buf())
        .or_insert_with(|| Arc::new(WireBytes::contributing_to(super::wire())))
        .clone()
}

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
    Some(payload_totals(WIRE.get()?))
}

/// Returns received and sent payload bytes for the canonical identity directory.
#[must_use]
pub fn slot_traffic(dir: &Path) -> Option<[u64; 2]> {
    let slot = dir.canonicalize().ok()?;
    let counters = SLOT_COUNTERS.get()?.lock().ok()?;
    let totals = payload_totals(counters.get(&slot)?);
    (totals != [0, 0]).then_some(totals)
}

fn payload_totals(wire: &dyapp_p2p_net::WireBytes) -> [u64; 2] {
    wire.totals()
        .0
        .into_iter()
        .fold([0_u64, 0_u64], |[received, sent], [incoming, outgoing]| {
            [
                received.saturating_add(incoming),
                sent.saturating_add(outgoing),
            ]
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_slot_counters_keep_payloads_separate() {
        use dyapp_p2p_net::Dir;

        let first = dyapp_test_support::test_dir().unwrap();
        let second = dyapp_test_support::test_dir().unwrap();
        let first_slot = first.path().canonicalize().unwrap();
        let second_slot = second.path().canonicalize().unwrap();
        let foreground = slot_wire(&first_slot);
        let background = slot_wire(&first_slot);
        let other = slot_wire(&second_slot);
        assert_eq!(slot_traffic(&first_slot), None);
        foreground.add(WireBytes::OTHER, Dir::In, 8);
        other.add(WireBytes::OTHER, Dir::In, 19);
        background.add(WireBytes::OTHER, Dir::Out, 13);
        assert_eq!(slot_traffic(&first_slot), Some([8, 13]));
        assert_eq!(slot_traffic(&second_slot), Some([19, 0]));
    }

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
