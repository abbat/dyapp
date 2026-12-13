//! The profile editor's photo commands over the client store. The page sends a picked file
//! decoded to straight RGBA, and the shared core fits and encodes it with its thumbnail.

use std::path::Path;

use dyapp_client::photo::prepare::Purpose;
use dyapp_client::photo::{profile_acceptable, ProfileImage};
use dyapp_client::store::profile_photos::PhotoEdit;
use dyapp_client::store::{Error, Store};
use dyapp_identity::Identity;
use dyapp_profile::Profile;

use crate::profile::{self, View};

fn change(
    dir: &Path,
    identity: &Identity,
    edit: impl FnOnce(&mut Store) -> Result<Profile, Error>,
) -> Result<View, String> {
    let mut store = profile::open(dir, identity)?;
    let draft = edit(&mut store).map_err(|error| match error {
        Error::PhotoRefused => "photoRefused".to_string(),
        Error::PhotoChanged => "photoChanged".to_string(),
        error => error.to_string(),
    })?;
    profile::view(&draft, profile::today()?, Some(&store))
}

fn add(dir: &Path, identity: &Identity, full: &[u8], thumbnail: &[u8]) -> Result<View, String> {
    if !profile_acceptable(full, ProfileImage::PreparedOriginal)
        || !profile_acceptable(thumbnail, ProfileImage::Thumbnail)
    {
        return Err("corrupted".into());
    }
    change(dir, identity, |store| {
        store.add_profile_photo(full, thumbnail)
    })
}

async fn on_identity<T: Send + 'static>(
    state: &crate::IdentityState,
    work: impl FnOnce(&Path, &Identity) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let lease = state.lease()?;
    let (identity, dir) = lease.active().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _lease = lease;
        work(&dir, &identity)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Adds a photo to the draft from decoded RGBA. Errors are `tooLarge`, `unsupported`,
/// `corrupted`, `photoRefused` or a storage message.
#[tauri::command]
pub(crate) async fn add_profile_photo(
    state: tauri::State<'_, crate::IdentityState>,
    request: tauri::ipc::Request<'_>,
) -> Result<View, String> {
    let (rgba, width, height) =
        crate::photo_prepare::pixels(request.headers(), request.body(), Purpose::Profile)?;
    on_identity(&state, move |dir, identity| {
        let photo = crate::photo_prepare::prepared(&rgba, width, height, Purpose::Profile)?;
        add(dir, identity, &photo.full, &photo.thumbnail)
    })
    .await
}

/// Applies `edit` only to the photo list the page showed as `revision`, inside the store
/// writer. A list changed since then is `photoChanged`; nothing is retried.
fn checked(
    dir: &Path,
    identity: &Identity,
    revision: &[u8],
    edit: PhotoEdit,
) -> Result<View, String> {
    change(dir, identity, |store| {
        store.edit_profile_photos(revision, edit)
    })
}

/// Drops a photo from the draft; the next publish drops it from the network. Errors are
/// `photoChanged`, `photoRefused` or a storage message.
#[tauri::command]
pub(crate) async fn remove_profile_photo(
    state: tauri::State<'_, crate::IdentityState>,
    index: usize,
    revision: Vec<u8>,
) -> Result<View, String> {
    on_identity(&state, move |dir, identity| {
        checked(dir, identity, &revision, PhotoEdit::Remove(index))
    })
    .await
}

/// Moves a photo within the draft; the first one is the main photo. Errors as for removal.
#[tauri::command]
pub(crate) async fn move_profile_photo(
    state: tauri::State<'_, crate::IdentityState>,
    from: usize,
    to: usize,
    revision: Vec<u8>,
) -> Result<View, String> {
    on_identity(&state, move |dir, identity| {
        checked(dir, identity, &revision, PhotoEdit::Move { from, to })
    })
    .await
}

type ProfilePhotoHash = [u8; 32];

/// One stored blob of the owner's photos, for the editor.
#[tauri::command]
pub(crate) async fn profile_photo(
    state: tauri::State<'_, crate::IdentityState>,
    hash: ProfilePhotoHash,
) -> Result<tauri::ipc::Response, String> {
    let bytes = on_identity(&state, move |dir, identity| {
        profile::open(dir, identity)?
            .profile_photo(&hash)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "notFound".to_string())
    })
    .await?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[cfg(test)]
mod tests {
    use super::{add, checked, Identity, PhotoEdit, ProfilePhotoHash};
    use image::{ImageFormat, RgbImage};
    use std::io::Cursor;

    fn encoded(format: ImageFormat, width: u32) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        RgbImage::new(width, 2)
            .write_to(&mut bytes, format)
            .unwrap();
        bytes.into_inner()
    }

    #[test]
    fn profile_photo_hash_requires_exactly_32_bytes() {
        let hash = serde_json::to_value([7_u8; 32]).unwrap();
        assert_eq!(
            serde_json::from_value::<ProfilePhotoHash>(hash).unwrap(),
            [7; 32]
        );
        for length in [31, 33] {
            let hash = serde_json::to_value(vec![7_u8; length]).unwrap();
            assert!(serde_json::from_value::<ProfilePhotoHash>(hash).is_err());
        }
    }

    #[test]
    fn the_editor_lists_thumbnails_in_order_and_refuses_what_is_not_a_jpeg() {
        let dir = std::env::temp_dir().join(format!("dyapp-photos-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let identity = Identity::try_generate().unwrap();
        let (first, second) = (
            encoded(ImageFormat::Jpeg, 3),
            encoded(ImageFormat::Jpeg, 300),
        );
        let refused = add(&dir, &identity, &first, &[1, 2, 3]).unwrap_err();
        assert_eq!(refused, "corrupted");
        let png = encoded(ImageFormat::Png, 3);
        assert_eq!(add(&dir, &identity, &png, &first).unwrap_err(), "corrupted");

        add(&dir, &identity, &first, &first).unwrap();
        let added = add(&dir, &identity, &second, &second).unwrap();
        let moved = PhotoEdit::Move { from: 1, to: 0 };
        let moved = checked(&dir, &identity, &added.photo_revision, moved).unwrap();
        assert_eq!(
            moved.draft.photos,
            [added.draft.photos[1].clone(), added.draft.photos[0].clone()]
        );
        assert_ne!(moved.photo_revision, added.photo_revision);

        // A competing action still holding the list before the move changes nothing.
        let stale = checked(&dir, &identity, &added.photo_revision, PhotoEdit::Remove(0));
        assert_eq!(stale.unwrap_err(), "photoChanged");
        let kept = crate::profile::load(&dir, &identity).unwrap();
        assert_eq!(kept.draft.photos, moved.draft.photos);
        assert_eq!(kept.photo_revision, moved.photo_revision);
        let removed = checked(&dir, &identity, &kept.photo_revision, PhotoEdit::Remove(0)).unwrap();
        assert_eq!(removed.draft.photos, [added.draft.photos[0].clone()]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
