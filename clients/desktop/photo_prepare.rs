//! Shared photo preparation for the profile and chat commands. The core picks the decode size,
//! the page decodes the picked file upright into straight RGBA at that size, and the core fits
//! and encodes it, so EXIF, GPS, colour profiles and appended bytes never leave the computer.

use dyapp_client::photo::prepare::{self, PreparedPhoto, Purpose};
use tauri::http::HeaderMap;
use tauri::ipc::InvokeBody;

/// Which shared preparation policy the page asks for.
#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum PhotoPurpose {
    Profile,
    Chat,
}

impl From<PhotoPurpose> for Purpose {
    fn from(value: PhotoPurpose) -> Self {
        match value {
            PhotoPurpose::Profile => Self::Profile,
            PhotoPurpose::Chat => Self::Chat,
        }
    }
}

/// Upright size the page decodes the picked file to.
#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) struct Plan {
    width: u32,
    height: u32,
}

/// Largest picked file the page may read.
#[tauri::command]
pub(crate) fn photo_picked_byte_limit() -> u64 {
    prepare::MAX_PICKED_BYTES
}

/// Decode size for a picked file. Errors are `unsupported` or `tooLarge`.
#[tauri::command]
pub(crate) fn photo_decode_plan(
    mime: &str,
    width: u32,
    height: u32,
    bytes: u64,
    purpose: PhotoPurpose,
) -> Result<Plan, String> {
    let plan = prepare::decode_plan(mime, width, height, bytes, purpose.into())
        .map_err(|e| e.to_string())?;
    Ok(Plan {
        width: plan.width,
        height: plan.height,
    })
}

/// Admit the encoded frame before the `WebView` allocates decoded pixels.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts IPC requests by value"
)]
pub(crate) fn check_picked_image(request: tauri::ipc::Request<'_>) -> Result<(), String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("unsupported".into());
    };
    let mime = header(request.headers(), "dyapp-image-type")?;
    let purpose = header(request.headers(), "dyapp-image-use")?;
    validate_picked_image(bytes, mime, purpose).map_err(|error| error.to_string())
}

fn validate_picked_image(
    bytes: &[u8],
    mime: &str,
    purpose: &str,
) -> Result<(), prepare::PrepareError> {
    use prepare::PrepareError::{TooLarge, Unsupported};
    let (max_bytes, max_pixels) = match purpose {
        "qr" => (2 * 1024 * 1024, 16_000_000),
        "photo" => (prepare::MAX_PICKED_BYTES, prepare::MAX_SOURCE_PIXELS),
        _ => return Err(Unsupported),
    };
    if bytes.len() as u64 > max_bytes {
        return Err(TooLarge);
    }
    let dimensions = match mime {
        "image/png" => png_size(bytes),
        "image/jpeg" => dyapp_client::photo::frame_size(bytes).ok(),
        _ => None,
    };
    let (width, height) = dimensions.ok_or(Unsupported)?;
    if width == 0 || height == 0 {
        return Err(Unsupported);
    }
    if u64::from(width) * u64::from(height) > max_pixels {
        return Err(TooLarge);
    }
    Ok(())
}

fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let header = bytes.get(..33)?;
    if !header.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR") {
        return None;
    }
    let width = u32::from_be_bytes(header[16..20].try_into().ok()?);
    let height = u32::from_be_bytes(header[20..24].try_into().ok()?);
    Some((width, height))
}

/// A header the page sets on a raw photo request; a missing one is `unsupported`.
pub(crate) fn header<'a>(headers: &'a HeaderMap, name: &str) -> Result<&'a str, String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| "unsupported".to_string())
}

/// The decoded RGBA body with its `dyapp-width` and `dyapp-height` headers.
pub(crate) fn pixels(
    headers: &HeaderMap,
    body: &InvokeBody,
    purpose: Purpose,
) -> Result<(Vec<u8>, u32, u32), String> {
    let side = |name| {
        header(headers, name)?
            .parse::<u32>()
            .map_err(|_| "unsupported".to_string())
    };
    let (width, height) = (side("dyapp-width")?, side("dyapp-height")?);
    match body {
        InvokeBody::Raw(rgba) => {
            prepare::validate_frame(rgba.len(), width, height, purpose)
                .map_err(|error| error.to_string())?;
            Ok((rgba.clone(), width, height))
        }
        InvokeBody::Json(_) => Err("unsupported".into()),
    }
}

/// Fit and encode decoded pixels. Errors are `tooLarge` or `unsupported`.
pub(crate) fn prepared(
    rgba: &[u8],
    width: u32,
    height: u32,
    purpose: Purpose,
) -> Result<PreparedPhoto, String> {
    prepare::prepare_photo(rgba, width, height, purpose).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::{photo_decode_plan, pixels, prepared, HeaderMap, InvokeBody, PhotoPurpose, Plan};
    use dyapp_client::photo::prepare::Purpose;

    #[test]
    fn picked_images_check_geometry_before_decode() {
        use super::{prepare::PrepareError, validate_picked_image};

        let mut png = [0; 33];
        png[..16].copy_from_slice(b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR");
        png[16..20].copy_from_slice(&5000_u32.to_be_bytes());
        png[20..24].copy_from_slice(&5000_u32.to_be_bytes());
        assert_eq!(validate_picked_image(&png, "image/png", "photo"), Ok(()));
        assert_eq!(
            validate_picked_image(&png, "image/png", "qr"),
            Err(PrepareError::TooLarge)
        );
        assert_eq!(
            validate_picked_image(&png, "image/jpeg", "photo"),
            Err(PrepareError::Unsupported)
        );
        assert_eq!(
            validate_picked_image(&png[..24], "image/png", "photo"),
            Err(PrepareError::Unsupported)
        );
    }

    #[test]
    fn picked_jpeg_accepts_the_encoded_photo_and_rejects_truncation() {
        use super::{prepare::PrepareError, validate_picked_image};

        let photo = prepared(&[200; 8 * 6 * 4], 8, 6, Purpose::Chat).unwrap();
        for purpose in ["photo", "qr"] {
            assert_eq!(
                validate_picked_image(&photo.full, "image/jpeg", purpose),
                Ok(())
            );
            assert_eq!(
                validate_picked_image(&photo.full[..photo.full.len() - 2], "image/jpeg", purpose),
                Err(PrepareError::Unsupported)
            );
        }
    }

    #[test]
    fn the_core_picks_each_purpose_decode_size() {
        let plan = |purpose| photo_decode_plan("image/jpeg", 4000, 3000, 1, purpose);
        let profile = Plan {
            width: 2048,
            height: 1536,
        };
        assert_eq!(plan(PhotoPurpose::Profile), Ok(profile));
        assert_eq!(
            plan(PhotoPurpose::Chat),
            Ok(Plan {
                width: 2560,
                height: 1920
            })
        );
        let gif = photo_decode_plan("image/gif", 4, 4, 1, PhotoPurpose::Chat);
        assert_eq!(gif.unwrap_err(), "unsupported");
        let huge = photo_decode_plan("image/png", 9000, 9000, 1, PhotoPurpose::Chat);
        assert_eq!(huge.unwrap_err(), "tooLarge");
    }

    #[test]
    fn decoded_pixels_become_a_bare_jpeg() {
        let photo = prepared(&[200; 8 * 6 * 4], 8, 6, Purpose::Chat).unwrap();
        assert!(photo.full.starts_with(&[0xFF, 0xD8]));
        assert!(photo.thumbnail.starts_with(&[0xFF, 0xD8]));
        assert_eq!((photo.width, photo.height), (8, 6));
        let short = prepared(&[0; 7], 8, 6, Purpose::Chat);
        assert_eq!(short.unwrap_err(), "unsupported");
        let wide = prepared(&[0; 4], 2049, 1, Purpose::Profile);
        assert_eq!(wide.unwrap_err(), "tooLarge");
    }

    #[test]
    fn a_raw_body_needs_its_size_headers() {
        let mut headers = HeaderMap::new();
        let body = InvokeBody::Raw(vec![1, 2, 3, 4]);
        assert_eq!(
            pixels(&headers, &body, Purpose::Profile).unwrap_err(),
            "unsupported"
        );
        headers.insert("dyapp-width", "1".parse().unwrap());
        headers.insert("dyapp-height", "1".parse().unwrap());
        assert_eq!(
            pixels(&headers, &body, Purpose::Profile).unwrap(),
            (vec![1, 2, 3, 4], 1, 1)
        );
        let json = InvokeBody::Json(serde_json::Value::Null);
        assert_eq!(
            pixels(&headers, &json, Purpose::Profile).unwrap_err(),
            "unsupported"
        );
        headers.insert("dyapp-width", "wide".parse().unwrap());
        assert_eq!(
            pixels(&headers, &body, Purpose::Profile).unwrap_err(),
            "unsupported"
        );
        headers.insert("dyapp-width", "2049".parse().unwrap());
        assert_eq!(
            pixels(&headers, &body, Purpose::Profile).unwrap_err(),
            "tooLarge"
        );
        assert_eq!(
            pixels(&headers, &body, Purpose::Chat).unwrap_err(),
            "unsupported"
        );
    }
}
