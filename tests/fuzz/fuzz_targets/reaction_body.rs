#![no_main]
//! Canonical reaction operations: bounded fields, inventory and replay-safe re-encoding.

use dyapp_client::chat::reaction::Reaction;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    if let Ok(reaction) = Reaction::decode(data) {
        let encoded = reaction.encode().unwrap();
        assert_eq!(Reaction::decode(&encoded).unwrap(), reaction);
    }
});
