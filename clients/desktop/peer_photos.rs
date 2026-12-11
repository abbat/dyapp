//! Other people's profile photos: thumbnails and full images from the network's nodes, held in
//! memory only, so nothing on disk says whose profile the user looked at. A blob that is missing or
//! refused is not remembered, so the next view asks again.

pub(crate) use dyapp_client::peer_photo_cache::Cache as PhotoCache;
use std::path::Path;
use std::sync::{Arc, Mutex};

use dyapp_client::attachment;
use dyapp_client::photo::{self, prepare};
#[cfg(test)]
use dyapp_client::store::profile_photos::{MAX_PHOTO_BYTES, MAX_THUMBNAIL_BYTES};
use dyapp_identity::network::{self, Settings};

use crate::chat_photos::metered;
use crate::profile;
use crate::search::{ProfileCache, SearchState};

// Match the card batch size in ui/peer-photos.js and the thumbnail cache capacity.
const PEER_PHOTO_BATCH: usize = 256;

fn display_jpeg(bytes: &[u8], full: bool) -> Option<Vec<u8>> {
    if full {
        let frame = photo::decode_profile_original(bytes).ok()?;
        return prepare::prepare_photo(
            &frame.pixels,
            frame.width,
            frame.height,
            prepare::Purpose::Profile,
        )
        .ok()
        .map(|prepared| prepared.full);
    }
    let frame = photo::check_preview(bytes).ok()?;
    photo::make_preview(&frame.pixels, frame.width, frame.height, photo::MAX_BYTES).ok()
}

/// Fetches what the cache lacks over one set of connections, so a page of cards costs one connect.
/// Errors are `notConnected` or a storage message; a single blob's failure is not one.
async fn fetch_batch(
    cache: &Mutex<ProfileCache>,
    dir: &Path,
    hashes: &[Vec<u8>],
    full: bool,
) -> Result<(), String> {
    if hashes.len() > PEER_PHOTO_BATCH {
        return Err("too many peer photos in one request".into());
    }
    fetch(cache, dir, hashes, full).await
}

async fn fetch(
    cache: &Mutex<ProfileCache>,
    dir: &Path,
    hashes: &[Vec<u8>],
    full: bool,
) -> Result<(), String> {
    let (epoch, wanted, generation) = {
        let mut cache = cache.lock().map_err(|e| e.to_string())?;
        let epoch = cache.bind(dir)?;
        let (wanted, generation) = cache
            .with_current(epoch, |context, photos| {
                (photos.missing(context, hashes), context.generation())
            })?
            .ok_or("notConnected")?;
        (epoch, wanted, generation)
    };
    if wanted.is_empty() {
        return Ok(());
    }
    let active = network::load(dir, Settings::Active)
        .map_err(|e| e.to_string())?
        .ok_or("notConnected")?;
    let mut nodes = profile::reachable_at(dir, &active).await?;
    if nodes.is_empty() {
        return Err("notConnected".into());
    }
    for hash in &wanted {
        for node in &mut nodes {
            // The node checks nothing about the blob but `get_media` checks its hash, so another
            // node cannot do better after a refusal here.
            let Ok(bytes) = node.get_media(hash).await else {
                continue;
            };
            if let Some(bytes) = display_jpeg(&bytes, full) {
                let mut cache = cache.lock().map_err(|e| e.to_string())?;
                if cache.with_current(epoch, |context, photos| {
                    photos.put(context, &generation, hash.to_vec(), bytes, full)
                })? != Some(true)
                {
                    return Err("notConnected".into());
                }
            }
            break;
        }
    }
    Ok(())
}

/// Loads `hashes` into the memory cache; `full` selects the full-image bounds and limit.
#[tauri::command]
pub(crate) async fn fetch_peer_photos(
    state: tauri::State<'_, crate::IdentityState>,
    searching: tauri::State<'_, SearchState>,
    hashes: Vec<Vec<u8>>,
    full: bool,
) -> Result<(), String> {
    let lease = state.lease()?;
    let dir = lease.active().1.clone();
    let cache = Arc::clone(&searching.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _lease = lease;
        tauri::async_runtime::block_on(fetch_batch(&cache, &dir, &hashes, full))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The core-produced display JPEG; `notFound` when it was never fetched, was refused or evicted.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command state and request values by value"
)]
pub(crate) fn peer_photo(
    state: tauri::State<'_, crate::IdentityState>,
    searching: tauri::State<'_, SearchState>,
    hash: Vec<u8>,
) -> Result<tauri::ipc::Response, String> {
    let lease = state.lease()?;
    let mut cache = searching.0.lock().map_err(|e| e.to_string())?;
    let epoch = cache.bind(&lease.active().1)?;
    let bytes = cache
        .with_current(epoch, |context, photos| photos.get(context, &hash))?
        .flatten()
        .ok_or("notFound")?;
    Ok(tauri::ipc::Response::new(bytes))
}

/// Whether full images load without a tap now, under the chat originals' setting. Opening a
/// profile asks for its photos, so it counts as a contact's attachment.
#[tauri::command]
pub(crate) async fn peer_photo_auto(
    state: tauri::State<'_, crate::IdentityState>,
) -> Result<bool, String> {
    let mode = {
        let lease = state.lease()?;
        let (identity, dir) = lease.active();
        profile::open(dir, identity)?
            .auto_download()
            .map_err(|e| e.to_string())?
    };
    Ok(attachment::auto_download(mode, metered().await, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageFormat, RgbImage};
    use std::io::Cursor;

    fn encoded(format: ImageFormat) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        RgbImage::new(3, 2).write_to(&mut bytes, format).unwrap();
        bytes.into_inner()
    }

    #[test]
    fn only_bounded_core_encoded_jpegs_are_admitted() {
        let jpeg = encoded(ImageFormat::Jpeg);
        for full in [false, true] {
            let mut source = jpeg.clone();
            source.extend_from_slice(b"peer-controlled trailer");
            let display = display_jpeg(&source, full).unwrap();
            assert!(display.ends_with(&[0xFF, 0xD9]));
            assert_eq!(photo::frame_size(&display).unwrap(), (3, 2));
            assert!(display_jpeg(&encoded(ImageFormat::Png), full).is_none());
        }
        let mut wide = Cursor::new(Vec::new());
        RgbImage::new(dyapp_client::photo::MAX_SIDE + 1, 2)
            .write_to(&mut wide, ImageFormat::Jpeg)
            .unwrap();
        assert!(display_jpeg(wide.get_ref(), false).is_none());
        assert!(display_jpeg(wide.get_ref(), true).is_some());
        assert!(display_jpeg(&[0xFF, 0xD8, 0xFF, 0xE0], true).is_none());
        let mut oversized = jpeg.clone();
        let sof = oversized
            .windows(2)
            .position(|bytes| bytes == [0xFF, 0xC0])
            .unwrap();
        oversized[sof + 5..sof + 9].copy_from_slice(&[0x1F, 0x41, 0x1F, 0x41]);
        assert_eq!(photo::frame_size(&oversized).unwrap(), (8001, 8001));
        assert!(display_jpeg(&oversized, true).is_none());
        let mut padded = jpeg;
        padded.resize(MAX_THUMBNAIL_BYTES + 1, 0);
        assert!(display_jpeg(&padded, false).is_none());
        assert!(display_jpeg(&padded, true).is_some());
        padded.resize(MAX_PHOTO_BYTES + 1, 0);
        assert!(display_jpeg(&padded, true).is_none());
    }

    #[test]
    fn shared_activation_fences_photo_callbacks_and_discards_old_bytes() {
        let dir =
            std::env::temp_dir().join(format!("dyapp-photo-admission-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut cache = ProfileCache::default();
        let epoch = cache.bind(&dir).unwrap();
        let authority = Arc::clone(&cache.context);
        cache
            .with_current(epoch, |context, photos| {
                assert!(authority.try_lock().is_err());
                assert!(photos.put(context, &context.generation(), vec![1], vec![2], false));
                assert!(photos.put(context, &context.generation(), vec![3], vec![4], true));
            })
            .unwrap();
        authority.lock().unwrap().clear();
        assert_eq!(
            cache
                .with_current(epoch, |_, _| panic!("stale photo callback ran"))
                .unwrap(),
            None
        );
        let current = cache.bind(&dir).unwrap();
        assert_eq!(
            cache
                .with_current(current, |context, photos| (
                    photos.get(context, &[1]),
                    photos.get(context, &[3])
                ))
                .unwrap(),
            Some((None, None))
        );
    }

    #[tokio::test]
    async fn peer_photo_fetch_bounds_the_batch_before_cache_work() {
        let cache = Mutex::<ProfileCache>::default();
        let directory = Path::new("unused");
        let oversized = vec![vec![7; 32]; PEER_PHOTO_BATCH + 1];
        assert_eq!(
            fetch_batch(&cache, directory, &oversized, false).await,
            Err("too many peer photos in one request".into())
        );
    }

    #[tokio::test]
    async fn only_a_missing_well_formed_hash_needs_the_network_and_context_clears_the_cache() {
        let dir = std::env::temp_dir().join(format!("dyapp-peer-photos-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cache = Mutex::<ProfileCache>::default();
        let epoch = cache.lock().unwrap().bind(&dir).unwrap();
        let held = vec![7; 32];
        assert_eq!(
            cache
                .lock()
                .unwrap()
                .with_current(epoch, |context, photos| {
                    photos.put(context, &context.generation(), held.clone(), vec![1], false)
                })
                .unwrap(),
            Some(true)
        );
        let known = [held.clone(), vec![1, 2, 3]];
        assert_eq!(fetch(&cache, &dir, &known, false).await, Ok(()));
        let missing = [vec![8; 32]];
        assert_eq!(
            fetch(&cache, &dir, &missing, false).await,
            Err("notConnected".into())
        );
        cache.lock().unwrap().clear().unwrap();
        let mut cache = cache.lock().unwrap();
        let epoch = cache.epoch();
        assert_eq!(
            cache
                .with_current(epoch, |context, photos| photos.get(context, &held))
                .unwrap(),
            Some(None)
        );
    }
}
