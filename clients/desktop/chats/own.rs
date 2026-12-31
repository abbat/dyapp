//! Blocks, mutes, contact names and passes, which the owner's devices share, and a device leaving
//! the owner's list.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use dyapp_client::chat::PeerChange;
use dyapp_client::profiles::Profiles;
use dyapp_client::session::{Error, Session};
use dyapp_client::store::Store;
use dyapp_client::{Node, ReplicaSet};
use dyapp_identity::Identity;
use tauri::Manager;

use super::{open, Sessions};
use crate::identity_runtime::{ActiveIdentity, PreparedLink};
use crate::search::ProfileCache;
use crate::slot_keys::Keys;
use crate::IdentityState;

/// Makes `change` about `peer_id` here and, once the owner's devices share a group, stages it for
/// them: the next catch-up sends it, so this needs no network. Hold [`Sessions`] around the call.
/// Invalid notes or their target return `invalidNote`; other invalid changes return `invalidName`.
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub async fn change_peer(
    root: &Path,
    dir: &Path,
    identity: &Identity,
    peer_id: &str,
    change: PeerChange,
) -> Result<(), String> {
    if !change.valid(peer_id) {
        return Err(if matches!(change, PeerChange::Note(_)) {
            "invalidNote"
        } else {
            "invalidName"
        }
        .into());
    }
    let mut store = open(dir, identity)?;
    let owner = identity.peer_id();
    if let PeerChange::Note(note) = &change {
        dyapp_client::contact_notes::validate(&store, peer_id, note)
            .map_err(|error| error.to_string())?;
    }
    if let PeerChange::Favorite(favorite) = &change {
        dyapp_client::favorites::validate(&store, peer_id, *favorite)
            .map_err(|error| error.to_string())?;
    }
    let groups = store.known_groups().map_err(|e| e.to_string())?;
    if !groups.iter().any(|(_, peer)| *peer == owner) {
        let at = store
            .tick(dyapp_client::now() * 1000)
            .map_err(|e| e.to_string())?;
        return store
            .apply_peer_change(peer_id, &change, at, &[])
            .map_err(|e| e.to_string());
    }
    let device = crate::device_key(root, dir, identity)?;
    let seal_key = crate::sealing_key(root, dir, &store)?;
    let scores = dyapp_client::contact_verification::scores(dir).map_err(|e| e.to_string())?;
    let mut session =
        Session::open_or_create_with_scores(store, identity, &device, &seal_key, scores)
            .map_err(|e| e.to_string())?;
    session
        .change_peer(&mut [], peer_id, change, &seal_key)
        .await
        .map_err(|e| e.to_string())
}

/// Refreshes one contact's profile, the next in turn, since nothing else shows that a contact
/// dropped a device that stays silent. One request per catch-up: `now` picks the contact, so a lost
/// device of a contact goes within as many minutes as there are chats.
// shortcut: stateless round robin, a stored cursor if a skipped contact ever matters.
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub async fn refresh_contact(
    cache: &Mutex<ProfileCache>,
    dir: &Path,
    epoch: u64,
    store: &Store,
    node: &mut Node,
    cached: &mut Profiles,
    now: u64,
) {
    let Ok(Some(peer)) = dyapp_client::contact_verification::refresh_target(store, now) else {
        return;
    };
    if let Ok(verified) = crate::profile::fetch_profile(dir, node, &peer).await {
        if let Ok(mut shared) = cache.lock() {
            if let Ok(true) = shared.accept_if_current(epoch, verified.clone()) {
                let _ = cached.accept(verified);
            }
        }
    }
}

// A catch-up pass resumes exact staged writes after a failed send or restart. Session owns
// outbox backoff; this path never drafts another text.
pub(super) async fn retry_outbox(
    session: &mut Session,
    replicas: &mut ReplicaSet,
    seal_key: &[u8; 32],
) -> Result<(), String> {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_millis();
    let now_ms = i64::try_from(now_ms).map_err(|e| e.to_string())?;
    match session
        .retry_due(replicas.nodes_mut(), now_ms, seal_key)
        .await
    {
        Ok(()) => Ok(()),
        Err(error) => {
            let node = replicas
                .nodes_mut()
                .first_mut()
                .ok_or_else(|| "notConnected".to_string())?;
            Err(pass_error(session, node, error).await)
        }
    }
}

/// The failure of a catch-up pass that found this device revoked.
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub const REVOKED: &str = "revoked";

/// The pass's failure for `error` from reading the mailbox; see `Session::revoked_or`.
pub(super) async fn pass_error(session: &Session, node: &mut Node, error: Error) -> String {
    match session.revoked_or(node, error).await {
        Error::Revoked => REVOKED.to_owned(),
        error => error.to_string(),
    }
}

/// Tells the page to wipe the slot at `dir` after a pass that ended in [`REVOKED`]. The page checks
/// the slot, as another identity may open first. The legacy slot's folder is the config folder,
/// which names no slot, so the page leaves it alone: `slots::remove` refuses it anyway.
pub(super) fn wipe_if_revoked(app: &tauri::AppHandle, dir: &Path, passed: &Result<usize, String>) {
    if !passed.as_ref().is_err_and(|error| error == REVOKED) {
        return;
    }
    let slot = dir.file_name().map(|name| name.to_string_lossy());
    match (app.get_webview_window("main"), slot) {
        (Some(page), Some(slot)) => {
            let json = serde_json::Value::from(slot.as_ref());
            let dispatched = page
                .eval(format!(
                    "document.dispatchEvent(new CustomEvent('dyapp:device-revoked', {{ detail: {json} }}))"
                ))
                .is_ok();
            eprintln!("DYAPP_REVOKE slot={slot} dispatched={dispatched}");
        }
        (page, slot) => {
            eprintln!("DYAPP_REVOKE slot={slot:?} page={}", page.is_some());
        }
    }
}

/// The devices of the active identity; see `profile::devices`.
#[tauri::command]
pub(crate) async fn list_devices(
    app: tauri::AppHandle,
    state: tauri::State<'_, IdentityState>,
    live: bool,
) -> Result<Vec<crate::profile::Device>, String> {
    let lease = state.lease()?;
    let (identity, dir) = lease.active().clone();
    let root = crate::config_dir(&app)?;
    // The client store is not `Sync`, as in `crate::publish_profile`.
    tauri::async_runtime::spawn_blocking(move || {
        let _lease = lease;
        let this = crate::device_key(&root, &dir, &identity)?.public_key();
        tauri::async_runtime::block_on(crate::profile::devices(&dir, &identity, &this, live))
    })
    .await
    .map_err(|e| e.to_string())?
}

type RevocationKey = [u8; 32];

/// Revokes the owner's device with the mailbox key `device_key`; see `profile::revoke_device`.
#[tauri::command]
pub(crate) async fn revoke_device(
    state: tauri::State<'_, IdentityState>,
    device_key: RevocationKey,
) -> Result<crate::profile::View, String> {
    let lease = state.lease()?;
    let (identity, dir) = lease.active().clone();
    // The client store is not `Sync`, as in `crate::publish_profile`.
    tauri::async_runtime::spawn_blocking(move || {
        let _lease = lease;
        tauri::async_runtime::block_on(crate::profile::revoke_device(&dir, &identity, &device_key))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Prepare an immutable target and return the approval ID for the confirmation dialog.
#[tauri::command]
pub(crate) async fn check_link_code(
    app: tauri::AppHandle,
    state: tauri::State<'_, IdentityState>,
    code: String,
) -> Result<String, String> {
    let root = crate::config_dir(&app)?;
    let lease = state.lease()?;
    let approval = tauri::async_runtime::spawn_blocking(move || {
        prepare_link(&root, &lease, &code, crate::profile::unix_now()?)
    })
    .await
    .map_err(|error| error.to_string())??;
    state.save_link_approval(approval)
}

fn prepare_link(
    root: &Path,
    lease: &crate::identity_gate::Lease<ActiveIdentity>,
    code: &str,
    now: u64,
) -> Result<PreparedLink, String> {
    let (identity, dir) = lease.active();
    let registry = crate::slots::registry(root);
    let source = registry
        .list()?
        .into_iter()
        .find(|slot| &slot.dir == dir)
        .ok_or("The link source changed")?;
    // The desktop gate supplies selection generations for this prepared core view.
    let view = dyapp_client::identity_slots::ProfileView::default();
    let sender =
        registry.prepare_link_sender(&view, &source.id, &identity.peer_id(), code, &Keys, now)?;
    Ok(PreparedLink {
        view,
        sender,
        generation: lease.generation(),
    })
}

/// Confirm exactly one prepared target and retain identity admission through delivery.
#[tauri::command]
pub(crate) async fn send_link(
    state: tauri::State<'_, IdentityState>,
    approval_id: String,
) -> Result<(), String> {
    let lease = state.lease()?;
    let approval = state.take_link_approval(&approval_id, &lease)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _lease = lease;
        tauri::async_runtime::block_on(approval.sender.confirm_and_send_with(
            &Keys,
            &approval.view,
            crate::profile::unix_now()?,
            |network, dir| async move { crate::profile::connect_at(&dir, &network).await },
        ))
    })
    .await
    .map_err(|error| error.to_string())?
}

/// [`change_peer`] for a command of the active identity, under the session lock.
pub(crate) async fn command(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, IdentityState>,
    sessions: &tauri::State<'_, Sessions>,
    peer_id: String,
    change: PeerChange,
) -> Result<(), String> {
    command_with_readback(app, state, sessions, peer_id, change, |_, _, _| Ok(())).await
}

/// Run the change and its readback under the same identity lease.
pub(crate) async fn command_with_readback<T: Send + 'static>(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, IdentityState>,
    sessions: &tauri::State<'_, Sessions>,
    peer_id: String,
    change: PeerChange,
    readback: fn(&Path, &Identity, &str) -> Result<T, String>,
) -> Result<T, String> {
    let lease = state.lease()?;
    let root = crate::config_dir(app)?;
    let sessions = Arc::clone(&sessions.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _session = sessions.lock().map_err(|e| e.to_string())?;
        tauri::async_runtime::block_on(change_and_readback(
            &root, lease, &peer_id, change, readback,
        ))
    })
    .await
    .map_err(|e| e.to_string())?
}

async fn change_and_readback<T>(
    root: &Path,
    lease: crate::identity_gate::Lease<ActiveIdentity>,
    peer_id: &str,
    change: PeerChange,
    readback: impl FnOnce(&Path, &Identity, &str) -> Result<T, String>,
) -> Result<T, String> {
    let (identity, dir) = lease.active();
    change_peer(root, dir, identity, peer_id, change).await?;
    readback(dir, identity, peer_id)
}

#[cfg(test)]
mod tests {
    use super::super::tests::temp_dir;
    use super::*;

    #[tokio::test]
    async fn pass_reads_back_the_writing_identity_during_a_switch() {
        let root = temp_dir();
        let state = IdentityState::new();
        let owner = Arc::new(Identity::try_generate().unwrap());
        let next = Arc::new(Identity::try_generate().unwrap());
        let peer = Identity::try_generate().unwrap().peer_id();
        let next_dir = temp_dir();
        state
            .start_transition()
            .unwrap()
            .commit(Some((Arc::clone(&owner), root.clone())))
            .unwrap();
        let result = change_and_readback(
            &root,
            state.lease().unwrap(),
            &peer,
            PeerChange::Passed(true),
            |dir, identity, peer| {
                let transition = state.start_transition().unwrap();
                assert!(state.lease().is_err());
                assert_eq!(
                    transition.commit(Some((Arc::clone(&next), next_dir.clone()))),
                    Err(crate::identity_gate::GateError::NotDrained)
                );
                assert_eq!(identity.peer_id(), owner.peer_id());
                super::super::likes(dir, identity, peer)
            },
        )
        .await
        .unwrap();
        assert!(result.passed);
        state
            .start_transition()
            .unwrap()
            .commit(Some((Arc::clone(&next), next_dir.clone())))
            .unwrap();
        assert!(!super::super::likes(&next_dir, &next, &peer).unwrap().passed);
    }

    #[test]
    fn revocation_key_requires_exactly_32_bytes() {
        let valid = serde_json::to_value(vec![7_u8; 32]).unwrap();
        assert_eq!(
            serde_json::from_value::<RevocationKey>(valid).unwrap(),
            [7; 32]
        );
        for len in [31, 33] {
            let invalid = serde_json::to_value(vec![7_u8; len]).unwrap();
            assert!(serde_json::from_value::<RevocationKey>(invalid).is_err());
        }
    }

    #[test]
    fn owner_approval_is_single_use_and_rejects_an_earlier_selection() {
        let root = temp_dir();
        let (slot, owner, _) = crate::slots::create(&root, "file").unwrap();
        let active = (Arc::new(owner), slot.dir.clone());
        let state = IdentityState::new();
        let select = |value| {
            state.start_transition().unwrap().commit(value).unwrap();
        };
        select(Some(active.clone()));
        let invitation = dyapp_client::link::Invite::new([7; 32], 100).unwrap();
        let code = invitation.code().text();
        let prepare = || {
            state
                .save_link_approval(
                    prepare_link(&root, &state.lease().unwrap(), &code, 100).unwrap(),
                )
                .unwrap()
        };
        let prior_approval = prepare();
        select(None);
        select(Some(active));
        let lease = state.lease().unwrap();
        assert!(matches!(
            state.take_link_approval(&prior_approval, &lease),
            Err(error) if error == "Identity changed"
        ));
        let replaced = prepare();
        let current = prepare();
        assert!(state.take_link_approval(&replaced, &lease).is_err());
        let approval = state.take_link_approval(&current, &lease).unwrap();
        assert_eq!(approval.sender.code(), *invitation.code());
        assert!(state.take_link_approval(&current, &lease).is_err());
        assert!(!slot.dir.join("client.db").exists());
    }

    #[test]
    fn a_lone_device_applies_a_change_with_its_clock_value() {
        let (dir, alice) = (temp_dir(), Identity::try_generate().unwrap());
        let peer = Identity::try_generate().unwrap().peer_id();
        let change =
            |change| tauri::async_runtime::block_on(change_peer(&dir, &dir, &alice, &peer, change));
        change(PeerChange::Blocked(true)).unwrap();
        assert!(open(&dir, &alice).unwrap().blocked(&peer).unwrap());
        change(PeerChange::Blocked(false)).unwrap();
        let mut store = open(&dir, &alice).unwrap();
        assert!(!store.blocked(&peer).unwrap());
        // A stamped row refuses what a linked device did before this.
        assert!(!store
            .receive_peer_change(&peer, &PeerChange::Blocked(true), 1, 1_000, &[])
            .unwrap());
        drop(store);
        assert_eq!(
            change(PeerChange::Name("a\u{202e}b".to_owned())),
            Err("invalidName".to_owned())
        );
    }
}
