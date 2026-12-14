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

/// The outcome of comparing a grayscale frame with the expected contact pair.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum SafetyQrScan {
    /// The code matches the expected pair.
    Matched,
    /// The code belongs to a different pair.
    Foreign,
    /// The code payload is invalid.
    Invalid,
    /// The candidate could not be decoded.
    Unreadable,
    /// More than one code was detected.
    Multiple,
    /// No code was detected.
    NotFound,
    /// Invalid raster dimensions or pixel count.
    InvalidDimensions,
    /// An input peer ID is not canonical.
    InvalidPeerId,
}

/// The dimensions of a grayscale raster accepted by the shared contact QR scanner.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Record)]
pub struct SafetyQrFrameSize {
    /// Target raster width in pixels.
    pub width: u32,
    /// Target raster height in pixels.
    pub height: u32,
}

/// Fit the source dimensions before preparing a grayscale contact QR raster.
#[uniffi::export]
#[must_use]
pub fn safety_qr_frame_size(width: u32, height: u32) -> Option<SafetyQrFrameSize> {
    dyapp_client::qr::scan_frame_size(width, height)
        .map(|(width, height)| SafetyQrFrameSize { width, height })
}

/// Compare one grayscale frame without changing the contact's verification status.
#[uniffi::export]
#[must_use]
#[expect(
    clippy::needless_pass_by_value,
    reason = "UniFFI lifts owned arguments across the native language boundary"
)]
pub fn scan_safety_qr(
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    mine: String,
    theirs: String,
) -> SafetyQrScan {
    use dyapp_client::qr::{scan_frame, ScanError, ScanOutcome};

    match scan_frame(width as usize, height as usize, &pixels, &mine, &theirs) {
        Ok(ScanOutcome::Matched) => SafetyQrScan::Matched,
        Ok(ScanOutcome::Foreign) => SafetyQrScan::Foreign,
        Ok(ScanOutcome::Invalid) => SafetyQrScan::Invalid,
        Ok(ScanOutcome::Unreadable) => SafetyQrScan::Unreadable,
        Ok(ScanOutcome::Multiple) => SafetyQrScan::Multiple,
        Ok(ScanOutcome::NotFound) => SafetyQrScan::NotFound,
        Err(ScanError::Dimensions) => SafetyQrScan::InvalidDimensions,
        Err(ScanError::PeerId) => SafetyQrScan::InvalidPeerId,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_size_projects_the_shared_raster() {
        assert_eq!(safety_qr_frame_size(0, 1), None);
        assert_eq!(
            safety_qr_frame_size(4096, 3072),
            Some(SafetyQrFrameSize {
                width: 768,
                height: 576
            })
        );
    }

    #[test]
    fn safety_qr_scan_reports_input_errors() {
        assert_eq!(
            scan_safety_qr(u32::MAX, 1, vec![], String::new(), String::new()),
            SafetyQrScan::InvalidDimensions
        );
        assert_eq!(
            scan_safety_qr(1, 1, vec![255], String::new(), String::new()),
            SafetyQrScan::InvalidPeerId
        );
    }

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
