#![no_main]
//! Canonical reaction operations: bounded fields, inventory and replay-safe re-encoding.

use dyapp_client::chat::reaction::Reaction;
use std::borrow::Cow;

fn input(data: &[u8]) -> Cow<'_, [u8]> {
    let data = data.strip_suffix(b"\n").unwrap_or(data);
    if data.is_empty() || data.len() % 2 == 1 || !data.iter().all(u8::is_ascii_hexdigit) {
        return Cow::Borrowed(data);
    }
    let decoded: Option<Vec<u8>> = data
        .chunks_exact(2)
        .map(|pair| {
            let text = std::str::from_utf8(pair).ok()?;
            u8::from_str_radix(text, 16).ok()
        })
        .collect();
    decoded.map_or_else(|_| Cow::Borrowed(data), Cow::Owned)
}

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let data = input(data);
    if let Ok(reaction) = Reaction::decode(&data) {
        let encoded = reaction.encode().unwrap();
        assert_eq!(Reaction::decode(&encoded).unwrap(), reaction);
    }
});

#[cfg(test)]
mod tests {
    #[test]
    fn hex_seed_decodes_and_other_inputs_stay_raw() {
        assert_eq!(super::input(b"0a01\n").as_ref(), &[10, 1]);
        assert_eq!(super::input(b"abc").as_ref(), b"abc");
    }
}
