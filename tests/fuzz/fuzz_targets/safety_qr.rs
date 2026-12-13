#![no_main]
//! Safety QR payloads and bounded grayscale frames scanned from a contact.

use dyapp_client::qr::scan_frame;
use dyapp_identity::safety::qr_matches_peer_ids;

const MINE: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const THEIRS: &str = "2222222222222222222222222222222222222222222222222222222222222222";

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let Some((selector, data)) = data.split_first() else {
        return;
    };
    if selector & 1 == 0 {
        let _ = qr_matches_peer_ids(data, MINE, THEIRS);
        return;
    }
    if data.len() < 4 {
        return;
    }
    let width = usize::from(u16::from_le_bytes(data[0..2].try_into().unwrap()));
    let height = usize::from(u16::from_le_bytes(data[2..4].try_into().unwrap()));
    let _ = scan_frame(width, height, &data[4..], MINE, THEIRS);
});
