//! The desktop's active identity and transition admission.
use crate::identity_gate::{GateError, IdentityGate, Lease, Transition};
use crate::slots::{self, Opened};
use dyapp_client::identity_slots::{LinkSender, ProfileView, SelectionDurability};
use dyapp_identity::Identity;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub(super) type ActiveIdentity = (Arc<Identity>, PathBuf);

/// The one source of truth for the selected identity. Command-held leases are wired separately.
pub(super) struct IdentityState(Arc<IdentityGate<ActiveIdentity>>, Mutex<LinkApprovals>);

#[derive(Default)]
struct LinkApprovals {
    next_id: u64,
    pending: Option<(u64, PreparedLink)>,
}

pub(super) struct PreparedLink {
    pub(super) view: ProfileView,
    pub(super) sender: LinkSender,
    pub(super) generation: u64,
}

impl IdentityState {
    pub(super) fn new() -> Self {
        Self(IdentityGate::new(None), Mutex::default())
    }

    /// Keep this value alive through the command and all of its awaited work.
    pub(super) fn lease(&self) -> Result<Lease<ActiveIdentity>, String> {
        self.0.lease().map_err(gate_error)
    }

    pub(super) fn save_link_approval(&self, approval: PreparedLink) -> Result<String, String> {
        let mut approvals = self.1.lock().map_err(|error| error.to_string())?;
        let id = approvals.next_id;
        approvals.next_id = id.checked_add(1).ok_or("Link approval IDs exhausted")?;
        approvals.pending = Some((id, approval));
        Ok(id.to_string())
    }

    pub(super) fn take_link_approval(
        &self,
        id: &str,
        lease: &Lease<ActiveIdentity>,
    ) -> Result<PreparedLink, String> {
        let mut approvals = self.1.lock().map_err(|error| error.to_string())?;
        let pending = approvals
            .pending
            .take_if(|(pending_id, _)| id.parse() == Ok(*pending_id))
            .ok_or("Link approval changed")?;
        if pending.1.generation != lease.generation() {
            return Err(gate_error(GateError::Stale));
        }
        Ok(pending.1)
    }

    /// Closes admission before a command awaits the old slot's work.
    #[cfg(test)]
    pub(super) fn start_transition(&self) -> Result<Transition<ActiveIdentity>, String> {
        self.0.start_transition().map_err(gate_error)
    }

    /// Close admission before signalling cancellation to admitted work.
    pub(super) fn start_transition_with(
        &self,
        expected: Option<u64>,
        cancel: impl FnOnce(),
    ) -> Result<Transition<ActiveIdentity>, String> {
        let transition = self.0.start_transition_at(expected).map_err(gate_error)?;
        cancel();
        Ok(transition)
    }

    /// Wait without blocking Tauri's async executor. Dropping a failed transition reopens admission.
    pub(super) async fn drain(
        transition: Transition<ActiveIdentity>,
    ) -> Result<Transition<ActiveIdentity>, String> {
        tauri::async_runtime::spawn_blocking(move || Self::drain_blocking(transition))
            .await
            .map_err(|error| error.to_string())?
    }

    pub(super) fn drain_blocking(
        transition: Transition<ActiveIdentity>,
    ) -> Result<Transition<ActiveIdentity>, String> {
        transition.wait().map_err(gate_error)?;
        Ok(transition)
    }

    /// A failed slot mutation may have changed its key or active pointer. Reopen only the
    /// persisted selection; never silently admit a different remaining identity.
    pub(super) async fn reconcile(
        root: PathBuf,
        transition: Transition<ActiveIdentity>,
    ) -> Result<(), String> {
        tauri::async_runtime::spawn_blocking(move || Self::reconcile_blocking(&root, transition))
            .await
            .map_err(|error| error.to_string())?
    }

    pub(super) fn reconcile_blocking(
        root: &Path,
        transition: Transition<ActiveIdentity>,
    ) -> Result<(), String> {
        let previous_dir = transition
            .previous()
            .map_err(gate_error)?
            .map(|(_, dir)| dir);
        let opened = (|| -> Result<Opened, String> {
            let active_id = slots::active(root);
            let selected = slots::list(root)?.into_iter().find(|slot| {
                active_id.as_ref().map_or_else(
                    || previous_dir.as_ref() == Some(&slot.dir),
                    |id| id == &slot.id,
                )
            });
            match selected {
                Some(slot) => slots::inspect(root, slot),
                None => Ok(Opened::Picker),
            }
        })();
        respond(opened.unwrap_or(Opened::Picker), transition).map(|_| ())
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "Result::map_err invokes this classifier with an owned error"
)]
fn gate_error(error: GateError) -> String {
    match error {
        GateError::NoActive => "No identity is open".into(),
        GateError::Transitioning => "Identity is changing".into(),
        GateError::Stale => "Identity changed".into(),
        GateError::NotDrained => "Identity transition has running work".into(),
        GateError::Poisoned => "Identity state is unavailable".into(),
    }
}

pub(super) fn ready_result(
    mode: &str,
    peer_id: String,
    dir: &Path,
) -> HashMap<&'static str, String> {
    let mut result = HashMap::from([
        ("status", "ready".into()),
        ("mode", mode.to_owned()),
        ("peerId", peer_id),
    ]);
    if mode == "file" {
        result.insert("keyPath", dir.join("identity.key").display().to_string());
    }
    result
}

/// The page's view of an opened slot and its unlocked identity, if any.
pub(super) fn describe(opened: Opened) -> (HashMap<&'static str, String>, Option<ActiveIdentity>) {
    let mut result = HashMap::new();
    match opened {
        Opened::Ready(slot, identity) => {
            result = ready_result(slot.mode.unwrap_or_default(), identity.peer_id(), &slot.dir);
            result.insert("slot", slot.id);
            return (result, Some((Arc::new(identity), slot.dir)));
        }
        Opened::Setup => {
            result.insert("status", "setup".into());
        }
        Opened::Picker => {
            result.insert("status", "picker".into());
        }
        Opened::Recovery(slot, reason, peer_id) => {
            result.insert("status", "recovery".into());
            result.insert("reason", reason.into());
            result.insert("slot", slot.id);
            result.extend(slot.mode.map(|mode| ("mode", mode.into())));
            result.extend(peer_id.map(|peer_id| ("peerId", peer_id)));
        }
    }
    (result, None)
}

/// Mark a committed operation whose directory persistence is unconfirmed, without exposing
/// platform diagnostics or turning it into a retryable failure.
pub(super) fn with_durability(
    mut result: HashMap<&'static str, String>,
    detail: Option<&str>,
) -> HashMap<&'static str, String> {
    if detail.is_some() {
        result.insert("storageStatus", "unconfirmed".into());
    }
    result
}

fn respond_with_detail(
    opened: Opened,
    transition: Transition<ActiveIdentity>,
    detail: Option<&str>,
) -> Result<HashMap<&'static str, String>, String> {
    let (result, identity) = describe(opened);
    transition.commit(identity).map_err(gate_error)?;
    Ok(with_durability(result, detail))
}

/// Commits an opened identity only after admitted work has drained.
pub(super) fn respond(
    opened: Opened,
    transition: Transition<ActiveIdentity>,
) -> Result<HashMap<&'static str, String>, String> {
    respond_with_detail(opened, transition, None)
}

/// Commits a core-selected identity and reports its independent persistence outcome.
pub(super) fn respond_durable(
    opened: Opened,
    transition: Transition<ActiveIdentity>,
    durability: SelectionDurability,
) -> Result<HashMap<&'static str, String>, String> {
    let detail = match durability {
        SelectionDurability::Synced => None,
        SelectionDurability::Unconfirmed { detail } => Some(detail),
    };
    respond_with_detail(opened, transition, detail.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn transition_signals_cancellation_only_after_closing_admission() {
        let state = IdentityState::new();
        let transition = state
            .start_transition_with(None, || {
                assert!(matches!(state.0.lease(), Err(GateError::Transitioning)));
            })
            .unwrap();
        let called = Cell::new(false);
        assert!(state
            .start_transition_with(None, || called.set(true))
            .is_err());
        assert!(!called.get());
        drop(transition);
    }

    #[test]
    fn solve_registered_after_transition_signal_cancels_itself() {
        use crate::profile::ProfileState;
        use std::sync::atomic::Ordering;

        let gate = IdentityGate::new(Some("first"));
        let solving = ProfileState::default();
        let lease = gate.lease().unwrap();
        let transition = gate.start_transition().unwrap();
        solving.cancel(); // The transition signal precedes registration.
        let token = solving.begin().unwrap();
        assert!(!token.load(Ordering::Relaxed));
        if lease.transitioning().unwrap() {
            token.store(true, Ordering::Relaxed);
        }
        assert!(token.load(Ordering::Relaxed));
        drop(lease);
        transition.wait().unwrap();
        transition.commit(Some("second")).unwrap();
        assert!(!solving.begin().unwrap().load(Ordering::Relaxed));
    }

    #[tokio::test]
    async fn cancelled_caller_cannot_release_a_running_blocking_workers_lease() {
        let state = IdentityState::new();
        state
            .start_transition()
            .unwrap()
            .commit(Some((
                Arc::new(Identity::try_generate().unwrap()),
                PathBuf::from("first"),
            )))
            .unwrap();
        let lease = state.lease().unwrap();
        let (started_tx, started_rx) = tokio::sync::oneshot::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let caller = tokio::spawn(async move {
            tauri::async_runtime::spawn_blocking(move || {
                let _lease = lease;
                started_tx.send(()).unwrap();
                release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            })
            .await
            .unwrap();
        });
        tokio::time::timeout(Duration::from_secs(5), started_rx)
            .await
            .unwrap()
            .unwrap();
        caller.abort();
        let transition = state.start_transition().unwrap();
        assert_eq!(transition.commit(None), Err(GateError::NotDrained));
        release_tx.send(()).unwrap();
        let transition = state.start_transition().unwrap();
        IdentityState::drain(transition)
            .await
            .unwrap()
            .commit(None)
            .unwrap();
    }

    #[test]
    fn unconfirmed_persistence_is_visible_without_platform_diagnostics() {
        let result = with_durability(
            describe(Opened::Picker).0,
            Some("private filesystem detail"),
        );
        assert_eq!(result["storageStatus"], "unconfirmed");
        assert!(!result.values().any(|value| value.contains("filesystem")));
        assert!(!with_durability(describe(Opened::Picker).0, None).contains_key("storageStatus"));
    }

    #[tokio::test]
    async fn failed_removal_reopens_the_selection_and_never_another_identity() {
        let root = std::env::temp_dir().join(format!(
            "dyapp-reconcile-{}",
            Identity::try_generate().unwrap().peer_id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let (other, _, _) = slots::create(&root, "file").unwrap();
        let (slot, identity, _) = slots::create(&root, "file").unwrap();
        let peer_id = identity.peer_id();
        let state = IdentityState::new();
        state
            .start_transition()
            .unwrap()
            .commit(Some((Arc::new(identity), slot.dir.clone())))
            .unwrap();
        let paused = state.lease().unwrap();
        let draining = tokio::spawn(IdentityState::drain(state.start_transition().unwrap()));
        tokio::task::yield_now().await;
        assert!(!draining.is_finished());
        drop(paused);
        let transition = draining.await.unwrap().unwrap();
        assert!(slots::remove(&root, &slot.id, Some("wrong")).is_err());
        IdentityState::reconcile(root.clone(), transition)
            .await
            .unwrap();
        assert_eq!(state.lease().unwrap().active().1, slot.dir);

        // The selected slot is gone: the other identity stays closed until the person picks it.
        let transition = state.start_transition().unwrap();
        slots::remove(&root, &slot.id, Some(peer_id.as_str())).unwrap();
        IdentityState::reconcile(root.clone(), transition)
            .await
            .unwrap();
        assert!(matches!(state.0.lease(), Err(GateError::NoActive)));
        assert!(other.dir.exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn selection_waits_for_a_paused_lease_and_failed_selection_rolls_back() {
        let state = IdentityState::new();
        let first = Identity::try_generate().unwrap();
        let transition = state.start_transition().unwrap();
        transition
            .commit(Some((Arc::new(first), PathBuf::from("first"))))
            .unwrap();
        let lease = state.0.lease().unwrap();
        let transition = state.start_transition().unwrap();
        assert!(matches!(state.0.lease(), Err(GateError::Transitioning)));
        let draining = tokio::spawn(IdentityState::drain(transition));
        assert!(!draining.is_finished());
        drop(lease);
        let transition = draining.await.unwrap().unwrap();
        let second = Identity::try_generate().unwrap();
        transition
            .commit(Some((Arc::new(second), PathBuf::from("second"))))
            .unwrap();
        assert_eq!(state.lease().unwrap().active().1, PathBuf::from("second"));
        let transition = state.start_transition().unwrap();
        drop(transition);
        assert_eq!(state.lease().unwrap().active().1, PathBuf::from("second"));
    }
}
