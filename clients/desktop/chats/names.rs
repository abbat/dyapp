#![expect(unreachable_pub, reason = "Generated Tauri wrapper reexports")]
//! The names the page shows for peers and the local name this profile gives a contact.

use std::sync::Mutex;

use dyapp_client::chat::PeerChange;
use dyapp_client::store::Store;

use super::Sessions;
use crate::search::{ProfileCache, SearchState};
use crate::IdentityState;

// The WebView batches lookups in ui/peer-names.js.
const CONTACT_NAME_BATCH: usize = 256;

/// A peer's name for the page. `verified` is absent for a local name and for no name, which carry
/// no mark; an empty `name` means no name.
#[derive(Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub struct PeerNameView {
    pub peer_id: String,
    pub name: String,
    pub verified: Option<bool>,
    /// The hash of the first thumbnail; empty when no photo is known.
    pub photo: Vec<u8>,
}

/// The name and photo of each peer. A public name and the photo need the peer's profile in the
/// in-memory cache, so after a restart they return with the next search or chat fetch; a local name
/// is always there.
pub(crate) fn names(
    cache: &Mutex<ProfileCache>,
    store: &Store,
    peer_ids: Vec<String>,
) -> Result<Vec<PeerNameView>, String> {
    if peer_ids.len() > CONTACT_NAME_BATCH {
        return Err("too many contact names in one request".into());
    }
    let (_, profiles) = cache.lock().map_err(|e| e.to_string())?.snapshot()?;
    let mut views = Vec::with_capacity(peer_ids.len());
    for peer_id in peer_ids {
        let shown = store
            .contact_view(&peer_id, profiles.get(&peer_id))
            .map_err(|error| error.to_string())?;
        views.push(PeerNameView {
            peer_id,
            name: shown.name,
            verified: shown.verified,
            photo: shown.photo,
        });
    }
    Ok(views)
}

/// Names for the peers on screen, for the active identity.
#[expect(unreachable_pub, reason = "Retained Tauri export visibility")]
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command state and request values by value"
)]
pub fn contact_names(
    state: tauri::State<'_, IdentityState>,
    searching: tauri::State<'_, SearchState>,
    peer_ids: Vec<String>,
) -> Result<Vec<PeerNameView>, String> {
    let lease = state.lease()?;
    let (identity, dir) = lease.active();
    let store = super::open(dir, identity)?;
    searching.0.lock().map_err(|e| e.to_string())?.bind(dir)?;
    names(&searching.0, &store, peer_ids)
}

/// Gives a peer with a visible chat a local name; an empty name removes it.
#[expect(unreachable_pub, reason = "Retained Tauri export visibility")]
#[tauri::command]
pub async fn set_contact_name(
    app: tauri::AppHandle,
    state: tauri::State<'_, IdentityState>,
    sessions: tauri::State<'_, Sessions>,
    peer_id: String,
    name: String,
) -> Result<(), String> {
    {
        let lease = state.lease()?;
        let (identity, dir) = lease.active();
        super::open_visible_chat(dir, identity, &peer_id)?;
    }
    let change = PeerChange::Name(name.trim().to_owned());
    super::own::command(&app, &state, &sessions, peer_id, change).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use dyapp_identity::Identity;
    use dyapp_profile::{Photo, Profile};

    #[test]
    fn contact_names_bound_the_number_of_peers_per_request() {
        let owner = Identity::try_generate().unwrap();
        let peer = Identity::try_generate().unwrap().peer_id();
        let dir = super::super::tests::temp_dir();
        let store = Store::open(&dir.join("client.db"), &owner).unwrap();
        let cache = Mutex::<ProfileCache>::default();

        let batch = vec![peer.clone(); CONTACT_NAME_BATCH];
        assert_eq!(
            names(&cache, &store, batch).unwrap().len(),
            CONTACT_NAME_BATCH
        );
        let oversized = vec![peer; CONTACT_NAME_BATCH + 1];
        assert_eq!(
            names(&cache, &store, oversized).unwrap_err(),
            "too many contact names in one request"
        );
    }

    #[test]
    fn a_local_name_wins_and_a_public_name_needs_a_profile_and_carries_its_mark() {
        let (me, bob) = (
            Identity::try_generate().unwrap(),
            Identity::try_generate().unwrap(),
        );
        let dir = super::super::tests::temp_dir();
        let store = Store::open(&dir.join("client.db"), &me).unwrap();
        let cache = Mutex::<ProfileCache>::default();
        let peer = bob.peer_id();
        let read = || names(&cache, &store, vec![peer.clone()]).unwrap().remove(0);
        let view = |name: &str, verified| PeerNameView {
            peer_id: peer.clone(),
            name: name.to_owned(),
            verified,
            photo: Vec::new(),
        };

        assert_eq!(read(), view("", None));
        store.set_local_name(&peer, "Bobby").unwrap();
        assert_eq!(read(), view("Bobby", None));
        store.set_local_name(&peer, "").unwrap();

        let profile = Profile {
            version: 3,
            name: "Bob".to_owned(),
            ..Default::default()
        };
        let current = dyapp_profile::verify(&profile.sign(&bob)).unwrap();
        assert!(cache
            .lock()
            .unwrap()
            .accept_if_current(0, current.clone())
            .unwrap());
        assert_eq!(read(), view("Bob", Some(false)));
        store.set_verified(&current).unwrap();
        assert_eq!(read(), view("Bob", Some(true)));
        store.set_local_name(&peer, "Bobby").unwrap();
        assert_eq!(read(), view("Bobby", None));

        let photos = vec![Photo {
            full: vec![vec![1; 32]],
            thumbnail: vec![2; 32],
        }];
        let newer = Profile {
            version: 4,
            photos,
            ..profile
        };
        let newer = dyapp_profile::verify(&newer.sign(&bob)).unwrap();
        assert!(cache.lock().unwrap().accept_if_current(0, newer).unwrap());
        assert_eq!(read().photo, vec![2; 32]);

        drop(store);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
