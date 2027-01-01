#![no_main]
//! Key-package and group replies from an untrusted node.

use dyapp_fuzz::{split, IDENTITY, PEER};
use libp2p as _;
use tokio as _;

mod fixtures {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../rust/client/src/reply_fixtures.rs"
    ));
}

fn fetch_key_package(
    selector: u8,
    data: &[u8],
    identity: &dyapp_identity::Identity,
    wrong: &dyapp_identity::Identity,
) -> Option<()> {
    fixtures::fetch_key_package(selector, data, identity, wrong)
}

fn fetch_group(selector: u8, data: &[u8]) -> Option<()> {
    fixtures::fetch_group(selector, data)
}

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let Some((selector, data)) = split(data) else {
        return;
    };
    if selector & 4 == 0 {
        let _ = fetch_key_package(selector, data, &IDENTITY, &PEER);
    } else {
        let _ = fetch_group(selector, data);
    }
});
