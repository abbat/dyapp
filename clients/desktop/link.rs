#![expect(unreachable_pub, reason = "Generated Tauri wrapper reexports")]
//! The new computer's side of device linking: the code, the wait for the record and the slot the
//! record becomes. The device key and the one-use key stay in memory until the record arrives, so
//! nothing of a link survives a restart before that. [`crate::profile::finish_link`] does the rest.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use dyapp_client::identity_slots::{self as core, Layout, LinkPhase, LinkReceiver, Registry};
use dyapp_identity::Identity;
use tauri::Manager as _;

use crate::safety::QrMatrix;
use crate::slots::{self, Opened};
use crate::{slot_keys, IdentityState};

type Receipt = HashMap<&'static str, String>;
type Receiver = LinkReceiver<Receipt, String, u64>;

#[derive(Default)]
struct Link {
    receiver: Option<Arc<Receiver>>,
    /// The slot this run's wizard made: a link replaces it, as it was made only to reach a node.
    wizard: Option<String>,
}

/// The link this computer waits for, at most one.
#[derive(Default)]
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub struct Links(Mutex<Link>);

impl Links {
    fn lock(&self) -> MutexGuard<'_, Link> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Notes slot `id` as made by this run.
    #[expect(unreachable_pub, reason = "Retained module API visibility")]
    pub fn made(&self, id: &str) {
        self.lock().wizard = Some(id.to_owned());
    }
}

/// A code to show, as text and as a QR matrix.
#[derive(serde::Serialize)]
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub struct Shown {
    code: String,
    qr: QrMatrix,
}

/// Starts a link from the open identity, in place of any earlier one.
#[expect(unreachable_pub, reason = "Retained Tauri export visibility")]
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command state and request values by value"
)]
pub fn start_link(
    app: tauri::AppHandle,
    state: tauri::State<'_, IdentityState>,
    links: tauri::State<'_, Links>,
) -> Result<Shown, String> {
    let lease = state.lease()?;
    let (identity, dir) = lease.active();
    let root = crate::config_dir(&app)?;
    let source = slots::list(&root)?
        .into_iter()
        .find(|slot| &slot.dir == dir)
        .ok_or("Unknown identity")?;
    let mut link = links.lock();
    let registry = Registry::new(root, Layout::Desktop);
    let invitation = registry.begin_link(
        &source.id,
        &identity.peer_id(),
        link.wizard.as_ref() == Some(&source.id),
        &slot_keys::Keys,
        dyapp_client::now(),
    )?;
    let receiver = Receiver::new(invitation, lease.generation())?;
    let code = receiver.code().text();
    let qr = crate::safety::matrix(code.as_bytes())?;
    if link
        .receiver
        .as_ref()
        .is_some_and(|previous| previous.cancel() == LinkPhase::Installing)
    {
        return Err("Link installation is in progress".into());
    }
    link.receiver = Some(Arc::new(receiver));
    Ok(Shown { code, qr })
}

/// Forgets the link. A record that arrives later cannot be opened.
#[expect(unreachable_pub, reason = "Retained Tauri export visibility")]
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command state and request values by value"
)]
pub fn cancel_link(links: tauri::State<'_, Links>) {
    let mut link = links.lock();
    if link
        .receiver
        .as_ref()
        .is_some_and(|receiver| receiver.cancel() != LinkPhase::Installing)
    {
        link.receiver = None;
    }
}

/// Whether the open identity is linked but has not listed itself yet.
#[expect(unreachable_pub, reason = "Retained Tauri export visibility")]
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command state and request values by value"
)]
pub fn link_pending(state: tauri::State<'_, IdentityState>) -> Result<bool, String> {
    let lease = state.lease()?;
    let (identity, dir) = lease.active();
    let store = crate::profile::open(dir, identity)?;
    let pending = store.link_pending().map_err(|e| e.to_string())?;
    Ok(pending.is_some())
}

#[cfg(feature = "ui-smoke")]
/// UI test only: hands the code to the smoke, which types it into the other client.
#[expect(unreachable_pub, reason = "Retained Tauri export visibility")]
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command state and request values by value"
)]
pub fn ui_test_link_code(app: tauri::AppHandle, code: String) -> Result<(), String> {
    if !std::env::args().any(|arg| arg == "--ui-test") {
        return Err("UI test only".into());
    }
    std::fs::write(crate::config_dir(&app)?.join("link-code"), code).map_err(|e| e.to_string())
}

/// Whether the open identity came to this computer by a link.
#[expect(unreachable_pub, reason = "Retained Tauri export visibility")]
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command state and request values by value"
)]
pub fn linked_device(state: tauri::State<'_, IdentityState>) -> Result<bool, String> {
    let lease = state.lease()?;
    let (identity, dir) = lease.active();
    let store = crate::profile::open(dir, identity)?;
    store.is_linked_device().map_err(|e| e.to_string())
}

/// Looks for the record once. `None` means keep waiting; a record opens its new slot, with the
/// result of `identity_state`. Errors are `expired`, which ends the link, or `notConnected` or a
/// node message, which do not: the next poll tries again. A link started elsewhere or left behind
/// by a change of identity is forgotten here.
#[expect(unreachable_pub, reason = "Retained Tauri export visibility")]
#[tauri::command]
pub async fn poll_link(
    app: tauri::AppHandle,
    links: tauri::State<'_, Links>,
) -> Result<Option<Receipt>, String> {
    let root = crate::config_dir(&app)?;
    let Some(receiver) = links.lock().receiver.clone() else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || {
        match receiver.phase() {
            LinkPhase::Completed | LinkPhase::Failed => return receiver.result()?.transpose(),
            LinkPhase::Waiting => {}
            _ => return Ok(None),
        }
        let state = app.state::<IdentityState>();
        let lease = state.lease()?;
        if lease.generation() != *receiver.generation() {
            let _ = receiver.cancel();
            return Ok(None);
        }
        let now = dyapp_client::now();
        let polled = tauri::async_runtime::block_on(receiver.poll_exclusive(
            &slot_keys::Keys,
            now,
            |network, dir| async move { crate::profile::connect_at(&dir, &network).await },
            |generation, received| {
                drop(lease);
                install(&app, &root, *generation, received)
            },
        ));
        let phase = polled.map_err(|error| {
            if now >= receiver.code().expires_at {
                let _ = receiver.cancel();
                "expired".into()
            } else {
                error
            }
        })?;
        match phase {
            LinkPhase::Completed | LinkPhase::Failed => receiver.result()?.transpose(),
            _ => Ok(None),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

fn install(
    app: &tauri::AppHandle,
    root: &Path,
    generation: u64,
    received: &mut core::ReceivedLink,
) -> Result<Receipt, String> {
    let state = app.state::<IdentityState>();
    let transition = crate::begin_identity_transition(app, &state, Some(generation))?;
    let transition = IdentityState::drain_blocking(transition)?;
    app.state::<crate::search::SearchState>().clear()?;
    app.state::<crate::NetworkState>().clear_checked()?;
    match received.install_with(&slot_keys::Keys, &save_device) {
        Ok((slot, identity, durability)) => crate::respond_durable(
            Opened::Ready(
                slot_keys::local(slot),
                Identity::from_secret(&identity.secret()),
            ),
            transition,
            durability.clone(),
        ),
        Err(error) => {
            IdentityState::reconcile_blocking(root, transition)?;
            Err(error.to_string())
        }
    }
}

/// Store and reopen the device credential using the linked slot's storage mode.
fn save_device(slot: &core::Slot, device: &Identity) -> Result<(), String> {
    let slot = slot_keys::local(slot);
    let (path, name) = (slot.device_path(), slot.device_name());
    crate::save_key(&slot, &path, &name, device)?;
    match crate::load_key(&slot, &path, &name)? {
        Some(saved) if saved.public_key() == device.public_key() => Ok(()),
        _ => Err("Saved device key does not reopen".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dyapp_client::link::Linked;
    use dyapp_identity::network::{self, Network, Settings};
    use dyapp_profile::Profile;
    use std::fs;

    fn run(name: &str, wizard: bool, published: bool) -> bool {
        let root = std::env::temp_dir().join(format!(
            "dyapp-link-{}-{name}-{}",
            std::process::id(),
            dyapp_client::now()
        ));
        fs::create_dir_all(&root).unwrap();
        let (old, current, _) = slots::create(&root, "file").unwrap();
        let rows = Network {
            seeds: vec!["127.0.0.1:1".into()],
            name: String::new(),
        };
        network::save(&old.dir, Settings::Active, &rows).unwrap();
        if published {
            let store = crate::profile::open(&old.dir, &current).unwrap();
            store.save_profile_draft(&Profile::default()).unwrap();
        }
        let device = Identity::try_generate().unwrap();
        let linked_identity = Identity::try_generate().unwrap();
        let linked = Linked {
            identity: Identity::from_secret(&linked_identity.secret()),
            state: b"state".to_vec(),
        };
        let registry = Registry::new(root.clone(), Layout::Desktop);
        let mut received = core::ReceivedLink::new(
            &registry,
            old.id.clone(),
            current.peer_id(),
            wizard,
            linked,
            Identity::from_secret(&device.secret()),
        );
        let (slot, _, _) = received
            .install_with(&slot_keys::Keys, &save_device)
            .unwrap();
        let slot = slot_keys::local(slot);

        assert_eq!(slots::active(&root).as_deref(), Some(slot.id.as_str()));
        let opened = crate::load(&slot).unwrap().unwrap();
        assert_eq!(opened.peer_id(), linked_identity.peer_id());
        let saved = crate::device_key(&root, &slot.dir, &linked_identity).unwrap();
        assert_eq!(saved.public_key(), device.public_key());
        let copied = network::load(&slot.dir, Settings::Active).unwrap();
        assert_eq!(copied, Some(rows));
        let store = crate::profile::open(&slot.dir, &linked_identity).unwrap();
        assert_eq!(store.link_pending().unwrap().unwrap(), b"state");
        // Windows cannot remove a directory with an open database in it.
        drop(store);

        let kept = slots::list(&root).unwrap().iter().any(|s| s.id == old.id);
        fs::remove_dir_all(root).unwrap();
        kept
    }

    #[test]
    fn a_record_makes_a_ready_slot_and_only_an_empty_wizard_slot_goes() {
        assert!(!run("wizard", true, false));
        assert!(run("settings", false, false));
        assert!(run("published", true, true));
    }
}
