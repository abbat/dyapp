//! Shared preview encoding and bounded decoding of hostile peer JPEGs.

use image::codecs::jpeg::JpegEncoder;
use image::imageops::{self, FilterType};
use image::RgbImage;
use jpeg_decoder::{Decoder, PixelFormat};
use std::borrow::Cow;

pub mod prepare;

/// Longest side of a preview, in pixels.
pub const MAX_SIDE: u32 = 320;
/// Largest preview, in bytes.
pub const MAX_BYTES: u32 = 24 * 1024;
const FALLBACK_SIDE: u32 = 160;
const QUALITIES: [u8; 5] = [80, 70, 60, 50, 40];
// A bounded RGB decode needs 300 KiB; a lying header gets no more than this.
const MAX_ALLOC: usize = 1024 * 1024;
// The JPEG decoder computes scan coordinates in blocks of eight using 16-bit arithmetic.
const JPEG_MAX_BLOCK_ALIGNED_SIDE: u32 = (u16::MAX / 8 * 8) as u32;

/// Why an image failed validation, encoding or bounded decoding.
#[derive(Debug, thiserror::Error)]
pub enum PhotoError {
    /// Invalid pixels or JPEG structure; the reason is safe to show to the caller.
    #[error("{0}")]
    Invalid(&'static str),
    /// Encoder or decoder failure.
    #[error("{0}")]
    Codec(String),
    /// No preview candidate fits the requested byte limit.
    #[error("no preview fits the byte limit")]
    ByteLimit,
}

/// Decoded preview pixels, four bytes per pixel, rows top to bottom.
#[derive(Debug, PartialEq, Eq)]
pub struct Rgba {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Exactly `width * height * 4` RGBA bytes.
    pub pixels: Vec<u8>,
}

fn failed(reason: &'static str) -> PhotoError {
    PhotoError::Invalid(reason)
}

/// Encode a metadata-free preview, flattening transparency onto white.
///
/// Tries quality 80 through 40 at 320 px, then 160 px, within at most 24 KiB.
///
/// # Errors
/// Rejects mismatched or overflowing dimensions, encoder failures, or a byte limit no preview fits.
pub fn make_preview(
    rgba: &[u8],
    width: u32,
    height: u32,
    max_bytes: u32,
) -> Result<Vec<u8>, PhotoError> {
    preview_rgb(&flatten(rgba, width, height)?, max_bytes)
}

fn flatten(rgba: &[u8], width: u32, height: u32) -> Result<RgbImage, PhotoError> {
    let expected = u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| failed("pixels do not match width and height"))?;
    if width == 0 || height == 0 || u64::try_from(rgba.len()).ok() != Some(expected) {
        return Err(failed("pixels do not match width and height"));
    }
    let (pixels, _) = rgba.as_chunks::<4>();
    let pixels = pixels
        .iter()
        .flat_map(|&[red, green, blue, alpha]| {
            let alpha = u32::from(alpha);
            #[expect(
                clippy::cast_possible_truncation,
                reason = "Rounded blending of u8 colors stays within 0..=255"
            )]
            [red, green, blue].map(|channel| {
                (u32::from(channel)
                    .saturating_mul(alpha)
                    .saturating_add(255u32.saturating_mul(255u32.saturating_sub(alpha)))
                    .saturating_add(127)
                    / 255) as u8
            })
        })
        .collect();
    RgbImage::from_raw(width, height, pixels)
        .ok_or_else(|| failed("pixels do not match width and height"))
}

fn preview_rgb(flat: &RgbImage, max_bytes: u32) -> Result<Vec<u8>, PhotoError> {
    let limit = max_bytes.min(MAX_BYTES) as usize;
    let mut image = Cow::Borrowed(flat);
    for side in [MAX_SIDE, FALLBACK_SIDE] {
        let (w, h) = fit(image.width(), image.height(), side);
        if (w, h) != image.dimensions() {
            image = Cow::Owned(imageops::resize(image.as_ref(), w, h, FilterType::Triangle));
        }
        for quality in QUALITIES {
            let mut jpeg = Vec::new();
            JpegEncoder::new_with_quality(&mut jpeg, quality)
                .encode_image(image.as_ref())
                .map_err(|error| PhotoError::Codec(error.to_string()))?;
            if jpeg.len() <= limit {
                return Ok(jpeg);
            }
        }
    }
    Err(PhotoError::ByteLimit)
}

pub(crate) fn fit(width: u32, height: u32, side: u32) -> (u32, u32) {
    let long = width.max(height);
    if long <= side {
        return (width, height);
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "v <= long and side < long, so dimensions stay in 1..=side"
    )]
    let scale = |v: u32| {
        u64::from(v)
            .saturating_mul(u64::from(side))
            .saturating_add(u64::from(long) / 2)
            .checked_div(u64::from(long))
            .unwrap_or(0)
            .max(1) as u32
    };
    (scale(width), scale(height))
}

/// The bounds for a received or newly prepared profile JPEG.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileImage {
    /// A received original, before platform decoding.
    Original,
    /// A locally prepared original, within the profile editor's decode target.
    PreparedOriginal,
    /// A profile thumbnail, within the shared preview bounds.
    Thumbnail,
}

/// Admit a profile JPEG before platform decoding, storage or in-memory cache insertion.
/// This checks framing only; platform decoders must still reject invalid pixel data.
#[must_use]
pub fn profile_acceptable(bytes: &[u8], kind: ProfileImage) -> bool {
    use crate::store::profile_photos::{fits, MAX_PHOTO_BYTES, MAX_THUMBNAIL_BYTES};

    let limit = if kind == ProfileImage::Thumbnail {
        MAX_THUMBNAIL_BYTES
    } else {
        MAX_PHOTO_BYTES
    };
    if !fits(bytes, limit) {
        return false;
    }
    let Ok((width, height)) = frame_size(bytes) else {
        return false;
    };
    if width == 0 || height == 0 {
        return false;
    }
    match kind {
        ProfileImage::Original => {
            width.max(height) <= JPEG_MAX_BLOCK_ALIGNED_SIDE
                && u64::from(width)
                    .checked_mul(u64::from(height))
                    .is_some_and(|pixels| pixels <= prepare::MAX_SOURCE_PIXELS)
        }
        ProfileImage::Thumbnail => width.max(height) <= MAX_SIDE,
        ProfileImage::PreparedOriginal => prepare::decode_plan(
            "image/jpeg",
            width,
            height,
            u64::try_from(bytes.len()).unwrap_or(u64::MAX),
            prepare::Purpose::Profile,
        )
        .is_ok_and(|plan| plan.width == width && plan.height == height),
    }
}

/// Decode a received profile original into opaque RGBA for native presentation.
///
/// # Errors
/// Rejects invalid JPEG framing, oversized decoded frames and codec failures.
pub fn decode_profile_original(bytes: &[u8]) -> Result<Rgba, PhotoError> {
    const DISPLAY_SIDE: u16 = 2048;
    const DISPLAY_BUFFER_BYTES: usize = DISPLAY_SIDE as usize * DISPLAY_SIDE as usize * 4;
    if !profile_acceptable(bytes, ProfileImage::Original) {
        return Err(failed("invalid profile original"));
    }
    std::panic::catch_unwind(|| {
        let (width, height) = frame_size(bytes)?;
        let mut decoder = Decoder::new(bytes);
        decoder.set_max_decoding_buffer_size(DISPLAY_BUFFER_BYTES);
        let (width, height) = if width.max(height) <= u32::from(DISPLAY_SIDE) {
            (width, height)
        } else {
            // The decoder rounds up to a supported IDCT scale. Request half the display
            // limit so the next supported step can still fit the bounded output frame.
            let (w, h) = fit(width, height, u32::from(DISPLAY_SIDE / 2));
            let (w, h) = decoder
                .scale(
                    u16::try_from(w).map_err(|_| failed("invalid display width"))?,
                    u16::try_from(h).map_err(|_| failed("invalid display height"))?,
                )
                .map_err(|error| PhotoError::Codec(error.to_string()))?;
            (u32::from(w), u32::from(h))
        };
        let frame = decode_pixels(decoder, width, height)?;
        let (target_width, target_height) = fit(width, height, u32::from(DISPLAY_SIDE));
        if (width, height) == (target_width, target_height) {
            return Ok(frame);
        }
        let source = image::RgbaImage::from_raw(width, height, frame.pixels)
            .ok_or_else(|| failed("invalid profile pixel buffer"))?;
        let pixels = imageops::resize(&source, target_width, target_height, FilterType::Triangle);
        Ok(Rgba {
            width: target_width,
            height: target_height,
            pixels: pixels.into_raw(),
        })
    })
    .unwrap_or_else(|_| Err(failed("decoder panic")))
}

/// Decode a peer preview with 24 KiB input, 320 px sides and a 1 MiB decoder allocation limit.
///
/// # Errors
/// Rejects malformed, oversized or unsupported JPEGs, decoder failures/panics and inconsistent pixels.
pub fn check_preview(bytes: &[u8]) -> Result<Rgba, PhotoError> {
    if bytes.len() > MAX_BYTES as usize {
        return Err(failed("preview over 24 KiB"));
    }
    let (width, height) = frame_size(bytes)?;
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return Err(failed("preview over 320 x 320"));
    }
    std::panic::catch_unwind(|| decode(bytes, width, height))
        .unwrap_or_else(|_| Err(failed("decoder panic")))
}

/// Inspect the only JPEG frame header before its first scan, without decoding pixels.
///
/// This does not impose preview size limits; callers decide the permitted input/frame bounds.
///
/// # Errors
/// Rejects incomplete JPEGs, malformed markers, missing frame headers and repeated frame headers.
pub fn frame_size(bytes: &[u8]) -> Result<(u32, u32), PhotoError> {
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return Err(failed("not a whole JPEG"));
    }
    let mut at = 2usize;
    let mut size = None;
    loop {
        let segment = bytes
            .get(at..at.saturating_add(4))
            .ok_or_else(|| failed("truncated JPEG header"))?;
        let [0xFF, marker, len_hi, len_lo] = *segment else {
            return Err(failed("bad JPEG marker"));
        };
        match marker {
            0x00 | 0x01 | 0xD0..=0xD9 | 0xFF => return Err(failed("bad JPEG marker")),
            0xDA => break,
            0xC0..=0xCF if !matches!(marker, 0xC4 | 0xC8 | 0xCC) => {
                let sof = bytes
                    .get(at.saturating_add(5)..at.saturating_add(9))
                    .ok_or_else(|| failed("truncated SOF"))?;
                let [height_hi, height_lo, width_hi, width_lo] = *sof else {
                    return Err(failed("truncated SOF"));
                };
                let height = u32::from(u16::from_be_bytes([height_hi, height_lo]));
                let width = u32::from(u16::from_be_bytes([width_hi, width_lo]));
                let components = bytes
                    .get(at.saturating_add(9))
                    .ok_or_else(|| failed("truncated SOF"))?;
                let expected_len = usize::from(*components)
                    .checked_mul(3)
                    .and_then(|length| length.checked_add(8));
                if *components == 0
                    || expected_len != Some(usize::from(u16::from_be_bytes([len_hi, len_lo])))
                {
                    return Err(failed("invalid SOF component count"));
                }
                if size.replace((width, height)).is_some() {
                    return Err(failed("repeated SOF"));
                }
            }
            _ => {}
        }
        at = at
            .saturating_add(2)
            .saturating_add(usize::from(u16::from_be_bytes([len_hi, len_lo])));
    }
    complete_frame(
        size,
        bytes.get(at..).ok_or_else(|| failed("truncated JPEG"))?,
    )
}

fn complete_frame(size: Option<(u32, u32)>, scan: &[u8]) -> Result<(u32, u32), PhotoError> {
    let size = size.ok_or_else(|| failed("no SOF before the scan"))?;
    if scan.windows(2).any(|pair| pair == [0xFF, 0xD9]) {
        Ok(size)
    } else {
        Err(failed("not a whole JPEG"))
    }
}

fn decode(bytes: &[u8], width: u32, height: u32) -> Result<Rgba, PhotoError> {
    let mut decoder = Decoder::new(bytes);
    decoder.set_max_decoding_buffer_size(MAX_ALLOC);
    decode_pixels(decoder, width, height)
}

fn decode_pixels(mut decoder: Decoder<&[u8]>, width: u32, height: u32) -> Result<Rgba, PhotoError> {
    let buffer = decoder
        .decode()
        .map_err(|error| PhotoError::Codec(error.to_string()))?;
    let info = decoder.info().ok_or_else(|| failed("missing JPEG frame"))?;
    if u32::from(info.width) != width || u32::from(info.height) != height {
        return Err(failed("JPEG frame changed during decoding"));
    }
    let pixels = usize::from(info.width)
        .checked_mul(usize::from(info.height))
        .ok_or_else(|| failed("preview dimensions overflow"))?;
    Ok(Rgba {
        width: u32::from(info.width),
        height: u32::from(info.height),
        pixels: rgba_pixels(&buffer, info.pixel_format, pixels)?,
    })
}

fn rgba_pixels(decoded: &[u8], format: PixelFormat, pixels: usize) -> Result<Vec<u8>, PhotoError> {
    let capacity = pixels
        .checked_mul(4)
        .ok_or_else(|| failed("preview buffer size overflow"))?;
    let mut rgba = Vec::with_capacity(capacity);
    match format {
        PixelFormat::RGB24
            if decoded.len()
                == pixels
                    .checked_mul(3)
                    .ok_or_else(|| failed("preview buffer size overflow"))? =>
        {
            for rgb in decoded.as_chunks::<3>().0 {
                rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
        }
        PixelFormat::L8 if decoded.len() == pixels => {
            for &value in decoded {
                rgba.extend_from_slice(&[value, value, value, 255]);
            }
        }
        _ => return Err(failed("unsupported preview pixel format")),
    }
    Ok(rgba)
}

#[cfg(test)]
#[path = "photo/profile_tests.rs"]
mod profile_tests;
#[cfg(test)]
mod tests;
