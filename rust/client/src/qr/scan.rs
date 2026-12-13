//! Bounded grayscale input for contact QR comparison.

const MAX_SIDE: u32 = 768;

/// Fit positive source dimensions to the scanner's raster bound, preserving the aspect ratio.
#[must_use]
pub fn scan_frame_size(width: u32, height: u32) -> Option<(u32, u32)> {
    (width != 0 && height != 0).then(|| crate::photo::fit(width, height, MAX_SIDE))
}

/// The comparison result, which does not record verification.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScanOutcome {
    /// One code matches the expected ordered pair.
    Matched,
    /// One valid code refers to a different pair.
    Foreign,
    /// One code has an invalid payload length or version.
    Invalid,
    /// One candidate code could not be decoded.
    Unreadable,
    /// The frame contains more than one candidate.
    Multiple,
    /// The frame contains no code.
    NotFound,
}

/// Why the input was rejected before decoding.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum ScanError {
    /// The frame is empty, oversized, or has an inconsistent pixel count.
    #[error("invalid QR image dimensions")]
    Dimensions,
    /// A peer identifier is not canonical.
    #[error("invalid Peer ID")]
    PeerId,
}

/// Compare one grayscale frame against the ordered peer IDs.
///
/// # Errors
/// Rejects invalid raster dimensions, pixel counts or peer identifiers.
pub fn scan_frame(
    width: usize,
    height: usize,
    pixels: &[u8],
    mine: &str,
    theirs: &str,
) -> Result<ScanOutcome, ScanError> {
    if width == 0
        || height == 0
        || width > MAX_SIDE as usize
        || height > MAX_SIDE as usize
        || width.checked_mul(height) != Some(pixels.len())
    {
        return Err(ScanError::Dimensions);
    }
    let expected =
        dyapp_identity::safety::qr_payload_for_peer_ids(theirs, mine).ok_or(ScanError::PeerId)?;
    let status = std::panic::catch_unwind(|| {
        let mut decoder = quircs::Quirc::default();
        let mut result = None;
        for code in decoder.identify(width, height, pixels) {
            if result.is_some() {
                return ScanOutcome::Multiple;
            }
            let status = match code.ok().and_then(|code| code.decode().ok()) {
                None => ScanOutcome::Unreadable,
                Some(data)
                    if data.payload.len() != expected.len()
                        || data.payload.first() != expected.first() =>
                {
                    ScanOutcome::Invalid
                }
                Some(data)
                    if dyapp_identity::safety::qr_matches_peer_ids(&data.payload, mine, theirs) =>
                {
                    ScanOutcome::Matched
                }
                Some(_) => ScanOutcome::Foreign,
            };
            result = Some(status);
        }
        result.unwrap_or(ScanOutcome::NotFound)
    });
    Ok(status.unwrap_or(ScanOutcome::Unreadable))
}

#[cfg(test)]
mod tests {
    use super::{scan_frame, scan_frame_size, ScanError, ScanOutcome, MAX_SIDE};
    use crate::qr::{matrix, QrMatrix};

    #[test]
    fn scanner_rejects_each_invalid_dimension_with_an_exact_pixel_count() {
        let alice = "11".repeat(32);
        let bob = "22".repeat(32);
        let oversized = MAX_SIDE as usize + 1;
        for (width, height) in [(0, 1), (1, 0), (oversized, 1), (1, oversized)] {
            let pixels = vec![255; width * height];
            assert_eq!(
                scan_frame(width, height, &pixels, &alice, &bob),
                Err(ScanError::Dimensions),
                "{width}x{height}"
            );
        }
    }

    #[test]
    fn frame_size_fits_the_decoder_raster() {
        assert_eq!(scan_frame_size(0, 100), None);
        assert_eq!(scan_frame_size(100, 0), None);
        assert_eq!(scan_frame_size(640, 480), Some((640, 480)));
        assert_eq!(scan_frame_size(4096, 3072), Some((768, 576)));
        assert_eq!(scan_frame_size(3072, 4096), Some((576, 768)));
        assert_eq!(scan_frame_size(1, u32::MAX), Some((1, 768)));
    }

    fn grayscale(matrix: &QrMatrix) -> (usize, Vec<u8>) {
        let modules_per_edge = usize::try_from(matrix.size).unwrap();
        let side = (modules_per_edge + 8) * 6;
        let mut pixels = vec![255; side * side];
        for (index, black) in matrix.modules.iter().enumerate() {
            if *black {
                let x = (index % modules_per_edge + 4) * 6;
                let y = (index / modules_per_edge + 4) * 6;
                for row in y..y + 6 {
                    pixels[row * side + x..row * side + x + 6].fill(0);
                }
            }
        }
        (side, pixels)
    }
    #[test]
    fn qr_scan_rejects_wrong_pair_bad_version_and_multiple_codes() {
        let alice = "11".repeat(32);
        let bob = "22".repeat(32);
        let carol = "33".repeat(32);
        let qr = matrix(&dyapp_identity::safety::qr_payload_for_peer_ids(&bob, &alice).unwrap())
            .unwrap();
        let (side, pixels) = grayscale(&qr);
        assert_eq!(
            scan_frame(side, side, &pixels, &alice, &bob).unwrap(),
            ScanOutcome::Matched
        );
        assert_eq!(
            scan_frame(side, side, &pixels, &bob, &alice).unwrap(),
            ScanOutcome::Foreign
        );
        assert_eq!(
            scan_frame(side, side, &pixels, &alice, &carol).unwrap(),
            ScanOutcome::Foreign
        );
        assert_eq!(
            scan_frame(side, side, &vec![255; side * side], &alice, &bob).unwrap(),
            ScanOutcome::NotFound
        );
        assert!(scan_frame(side, side, &pixels[..side], &alice, &bob).is_err());
        assert!(scan_frame(769, side, &pixels, &alice, &bob).is_err());
        assert!(scan_frame(usize::MAX, usize::MAX, &[], &alice, &bob).is_err());
        assert_eq!(
            scan_frame(768, 768, &vec![255; 768 * 768], &alice, &bob),
            Ok(ScanOutcome::NotFound)
        );

        let mut bad = dyapp_identity::safety::qr_payload_for_peer_ids(&bob, &alice).unwrap();
        bad[0] = 2;
        let bad_matrix = matrix(&bad).unwrap();
        let (bad_side, bad_pixels) = grayscale(&bad_matrix);
        assert_eq!(
            scan_frame(bad_side, bad_side, &bad_pixels, &alice, &bob).unwrap(),
            ScanOutcome::Invalid
        );

        let wide = side * 2;
        let mut two = vec![255; wide * side];
        for y in 0..side {
            let row = &pixels[y * side..(y + 1) * side];
            two[y * wide..y * wide + side].copy_from_slice(row);
            two[y * wide + side..(y + 1) * wide].copy_from_slice(row);
        }
        assert_eq!(
            scan_frame(wide, side, &two, &alice, &bob).unwrap(),
            ScanOutcome::Multiple
        );
    }
}
