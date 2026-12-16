use super::*;

#[test]
fn decoded_pixels_must_match_frame() {
    assert!(rgba_pixels(&[1, 2], PixelFormat::RGB24, 1).is_err());
    assert!(rgba_pixels(&[7, 8], PixelFormat::L8, 1).is_err());
    assert_eq!(
        rgba_pixels(&[7], PixelFormat::L8, 1).unwrap(),
        vec![7, 7, 7, 255]
    );
    assert_eq!(
        rgba_pixels(&[1, 2, 3], PixelFormat::RGB24, 1).unwrap(),
        vec![1, 2, 3, 255]
    );
}

#[test]
fn malformed_jpeg_does_not_panic_in_decoder() {
    let bytes = include_bytes!(
        "../../../../tests/fuzz/corpus/preview/b31fdd103ccba5f493ba6602325173fdcbca3eb1"
    );
    let (width, height) = frame_size(bytes).unwrap();
    assert!(std::panic::catch_unwind(|| decode(bytes, width, height)).is_ok());
}

#[test]
fn zero_component_progressive_jpeg_is_rejected_before_decoding() {
    let bytes = include_bytes!(
        "../../../../tests/fuzz/corpus/preview/oom-bbb3dd1fa081912ff61161850a90906b12d28f44"
    );
    assert!(frame_size(bytes).is_err());
    assert!(check_preview(bytes).is_err());
}

#[test]
fn invalid_marker_cannot_hide_an_oversized_frame() {
    let bytes = include_bytes!(
        "../../../../tests/fuzz/corpus/preview/oom-988e047b529a141c749937b6d42e292bf6795287"
    );
    assert_eq!(
        frame_size(bytes).unwrap_err().to_string(),
        "bad JPEG marker"
    );
    assert!(check_preview(bytes).is_err());
}

#[test]
fn empty_mismatched_and_overflowing_dimensions_are_rejected() {
    for (pixels, width, height) in [
        (&[][..], 0, 0),
        (&[0; 15][..], 2, 2),
        (&[][..], u32::MAX, u32::MAX),
    ] {
        let error = make_preview(pixels, width, height, MAX_BYTES).expect_err("invalid dimensions");
        assert_eq!(error.to_string(), "pixels do not match width and height");
    }
}

#[test]
fn small_transparent_image_is_metadata_free_and_flattens_to_white() {
    let jpeg = make_preview(&[0; 4 * 4 * 4], 4, 4, MAX_BYTES).expect("transparent image");
    assert!(jpeg.len() <= 24 * 1024);
    assert!(!jpeg.windows(4).any(|bytes| bytes == b"Exif"));
    assert_eq!(frame_size(&jpeg).expect("frame"), (4, 4));
    let decoded = check_preview(&jpeg).expect("bounded decode");
    assert_eq!((decoded.width, decoded.height), (4, 4));
    assert_eq!(decoded.pixels.len(), 4 * 4 * 4);
    assert!(decoded.pixels.iter().all(|&value| value > 245));
}

#[test]
fn preview_decodes_at_the_maximum_dimensions() {
    let source = RgbImage::from_pixel(MAX_SIDE, MAX_SIDE, image::Rgb([80, 120, 160]));
    let jpeg = preview_rgb(&source, MAX_BYTES).expect("encode a valid maximum-size preview");
    let decoded = check_preview(&jpeg).expect("decode a valid maximum-size preview");

    assert_eq!((decoded.width, decoded.height), (MAX_SIDE, MAX_SIDE));
    assert_eq!(decoded.pixels.len(), (MAX_SIDE * MAX_SIDE * 4) as usize);
}

#[test]
fn oversized_inputs_are_rejected_and_hostile_previews_do_not_panic() {
    assert!(check_preview(&vec![0; 24 * 1024 + 1]).is_err());
    let hostile = include_bytes!(
        "../../../../tests/fuzz/corpus/preview/b31fdd103ccba5f493ba6602325173fdcbca3eb1"
    );
    assert!(std::panic::catch_unwind(|| check_preview(hostile)).is_ok());
    assert!(check_preview(b"not JPEG").is_err());
}
