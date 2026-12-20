use super::{decode_profile_original, profile_acceptable, ProfileImage};

#[test]
fn original_decode_bounds_the_rgba_frame() {
    for (width, height) in [(4096, 32), (32, 4096), (17_000, 128)] {
        let source = image::RgbImage::from_pixel(width, height, image::Rgb([30, 60, 90]));
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut jpeg)
            .encode_image(&source)
            .unwrap();
        let decoded = decode_profile_original(&jpeg).unwrap();
        assert!((1..=2048).contains(&decoded.width.max(decoded.height)));
        assert_eq!(decoded.width > decoded.height, width > height);
        let (rgba, remainder) = decoded.pixels.as_chunks::<4>();
        assert_eq!(remainder, &[] as &[u8]);
        assert!(rgba.iter().all(|pixel| pixel[3] == 255));
        assert_eq!(
            decoded.pixels.len(),
            (decoded.width * decoded.height * 4) as usize
        );
    }
    assert!(decode_profile_original(&frame(4096, 32)).is_err());
}

/// A framing-only witness: dimension admission must not allocate or decode the claimed pixels.
fn frame(width: u16, height: u16) -> Vec<u8> {
    let mut bytes = vec![0xff, 0xd8, 0xff, 0xc0, 0, 11, 8];
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&[
        1, 1, 0x11, 0, 0xff, 0xda, 0, 8, 1, 1, 0, 0, 63, 0, 0xff, 0xd9,
    ]);
    bytes
}

fn padded(length: usize) -> Vec<u8> {
    let mut bytes = frame(3, 2);
    assert!(length >= bytes.len());
    bytes.resize(length, 0);
    bytes
}

#[test]
fn profile_pixel_and_editor_bounds_are_distinct_and_inclusive() {
    use ProfileImage::{Original, PreparedOriginal, Thumbnail};

    assert!(profile_acceptable(&frame(8_000, 8_000), Original));
    assert!(!profile_acceptable(&frame(8_001, 8_000), Original));
    assert!(!profile_acceptable(&frame(u16::MAX, u16::MAX), Original));
    for kind in [Original, PreparedOriginal, Thumbnail] {
        assert!(!profile_acceptable(&frame(0, 2), kind));
        assert!(!profile_acceptable(&frame(2, 0), kind));
        assert!(!profile_acceptable(b"not an image", kind));
        assert!(!profile_acceptable(
            include_bytes!("../attachment/original/validate/three-by-two.png"),
            kind,
        ));
    }
    assert!(profile_acceptable(&frame(320, 320), Thumbnail));
    assert!(!profile_acceptable(&frame(321, 2), Thumbnail));
    assert!(profile_acceptable(&frame(321, 2), Original));
    assert!(profile_acceptable(&frame(2_048, 2), PreparedOriginal));
    assert!(!profile_acceptable(&frame(2_049, 2), PreparedOriginal));
    assert!(profile_acceptable(&frame(2_049, 2), Original));
}

#[test]
fn profile_originals_respect_each_decoder_dimension_limit() {
    for (width, height) in [(65_528, 32), (32, 65_528)] {
        assert!(profile_acceptable(
            &frame(width, height),
            ProfileImage::Original
        ));
    }
    for (width, height) in [(65_529, 32), (32, 65_529)] {
        let jpeg = frame(width, height);
        assert!(!profile_acceptable(&jpeg, ProfileImage::Original));
        assert!(matches!(
            decode_profile_original(&jpeg),
            Err(super::PhotoError::Invalid("invalid profile original"))
        ));
    }
}

#[test]
fn profile_byte_limits_apply_before_decoding_and_differ_by_media_kind() {
    use ProfileImage::{Original, PreparedOriginal, Thumbnail};

    let thumbnail = padded(24 * 1024);
    let over_thumbnail = padded(24 * 1024 + 1);
    assert!(profile_acceptable(&thumbnail, Thumbnail));
    assert!(!profile_acceptable(&over_thumbnail, Thumbnail));
    assert!(profile_acceptable(&over_thumbnail, Original));
    for kind in [Original, PreparedOriginal] {
        assert!(profile_acceptable(&padded(1024 * 1024), kind));
        assert!(!profile_acceptable(&padded(1024 * 1024 + 1), kind));
    }
}
