//! The numbers two contacts compare out of band, so every client shows the same ones.

/// The 60 digits of a pair in groups of five; none for a Peer ID that is not canonical.
#[uniffi::export]
#[must_use]
#[expect(
    clippy::needless_pass_by_value,
    reason = "UniFFI lifts owned arguments across the native language boundary"
)]
pub fn safety_number_text(mine: String, theirs: String) -> Option<String> {
    dyapp_identity::safety::grouped_safety_number(&mine, &theirs)
}

/// The bytes of the QR code `mine` shows to `theirs`; none for a Peer ID that is not canonical.
#[uniffi::export]
#[must_use]
#[expect(
    clippy::needless_pass_by_value,
    reason = "UniFFI lifts owned arguments across the native language boundary"
)]
pub fn safety_qr_payload(mine: String, theirs: String) -> Option<Vec<u8>> {
    dyapp_identity::safety::qr_payload_for_peer_ids(&mine, &theirs)
}

/// Encode the fixed-length safety payload with the same binary QR encoder as desktop.
#[uniffi::export]
#[must_use]
#[expect(
    clippy::needless_pass_by_value,
    reason = "UniFFI lifts owned bytes across the native language boundary"
)]
pub fn safety_qr_matrix(payload: Vec<u8>) -> Option<crate::MobileQrMatrix> {
    if payload.len() != 65 {
        return None;
    }
    dyapp_client::qr::matrix(&payload).map(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pair_gets_the_shared_number_and_an_ordered_code() {
        let (a, b) = ("00".repeat(32), "11".repeat(32));
        let number = safety_number_text(a.clone(), b.clone()).unwrap();
        assert_eq!(
            number.replace(' ', ""),
            dyapp_identity::safety::safety_number_for_peer_ids(&a, &b).unwrap()
        );
        assert_eq!(safety_number_text(b.clone(), a.clone()).unwrap(), number);
        let shown = safety_qr_payload(a.clone(), b.clone()).unwrap();
        assert!(dyapp_identity::safety::qr_matches_peer_ids(&shown, &b, &a));
        assert_ne!(safety_qr_payload(b.clone(), a.clone()).unwrap(), shown);
    }

    #[test]
    fn binary_qr_matrix_requires_the_safety_payload_length() {
        let payload = safety_qr_payload("00".repeat(32), "11".repeat(32)).unwrap();
        let expected = dyapp_client::qr::matrix(&payload).map(crate::MobileQrMatrix::from);
        assert!(expected.is_some());
        assert_eq!(safety_qr_matrix(payload), expected);
        assert_eq!(safety_qr_matrix(vec![0; 64]), None);
        assert_eq!(safety_qr_matrix(vec![0; 66]), None);
    }

    #[test]
    fn a_peer_id_that_is_not_canonical_gets_nothing() {
        let (good, bad) = ("00".repeat(32), "AA".repeat(32));
        assert_eq!(safety_number_text(good.clone(), bad.clone()), None);
        assert_eq!(safety_qr_payload(bad, good), None);
    }
}
