//! A profile publisher uses only the selected identity folder's active network.

use crate::profile_draft::database;
use crate::profile_publish::{block_at, today};
use crate::CoreError;
use crate::{IdentityKey, PublicProfileDraft};
use dyapp_client::publish::SEARCH_NODES;
use dyapp_client::store::{ProfilePublication, Store};
use dyapp_client::{publish, search, Node};
use dyapp_identity::network::{self, Network, Settings};
use dyapp_p2p_net::Protocols;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

fn failed(error: impl std::fmt::Display) -> CoreError {
    CoreError::Failed(error.to_string())
}

/// Public fields and version returned only after the shared core verifies signed readback.
#[derive(Clone, Debug, uniffi::Record)]
pub struct ProfilePublished {
    /// The verified public profile fields.
    pub draft: PublicProfileDraft,
    /// The verified published version.
    pub version: u64,
    /// Current persisted editor fields, separately from the accepted public preview.
    pub current_draft: PublicProfileDraft,
    /// Current local version, possibly advanced by a later hide or publication.
    pub current_version: u64,
    /// Current local search visibility from the same snapshot as `current_draft`.
    pub hidden: bool,
    /// Current content differs from the accepted profile, excluding version-only changes.
    pub pending: bool,
}

impl ProfilePublished {
    pub(crate) fn from_outcome(outcome: &dyapp_client::store::ProfilePublicationOutcome) -> Self {
        Self {
            draft: PublicProfileDraft::from(&outcome.published),
            version: outcome.published.version,
            current_draft: PublicProfileDraft::from(&outcome.draft),
            current_version: outcome.draft.version,
            hidden: outcome.hidden,
            pending: outcome.pending,
        }
    }
}

/// Whether a profile was published and is hidden from search now.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ProfileVisibility {
    /// The last used version; zero until the first publication.
    pub version: u64,
    /// Hidden from search until the next publication.
    pub hidden: bool,
}

/// Read this identity's visibility; absence does not create a database.
#[uniffi::export]
///
/// # Errors
///
/// Returns an error if the identity directory is invalid, database metadata or
/// opening fails, or saved draft/visibility state cannot be read or decoded.
#[expect(
    clippy::needless_pass_by_value,
    reason = "UniFFI lifts owned arguments across the native language boundary"
)]
pub fn profile_visibility(
    dir: String,
    key: Arc<IdentityKey>,
) -> Result<ProfileVisibility, CoreError> {
    let path = database(&dir)?.join("client.db");
    match std::fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(ProfileVisibility {
                version: 0,
                hidden: false,
            });
        }
        Err(error) => return Err(failed(error)),
        Ok(_) => {}
    }
    let store = Store::open(&path, &key.identity).map_err(failed)?;
    let draft = store.profile_draft().map_err(failed)?.unwrap_or_default();
    Ok(ProfileVisibility {
        version: draft.version,
        hidden: store.profile_hidden().map_err(failed)?,
    })
}

pub(crate) fn active_network(dir: &Path) -> Result<Network, CoreError> {
    network::load(dir, Settings::Active)
        .map_err(failed)?
        .ok_or_else(|| CoreError::Failed("notConnected".into()))
}

/// Dial seeds with installation-scoped cached fallback after complete seed failure.
pub(crate) async fn connect_at(dir: &Path, network: &Network) -> Result<Node, CoreError> {
    dyapp_client::seed_connections::first_for_slot(network, dir)
        .await
        .map_err(failed)
}

/// Read a profile through the identity's shared health policy without adding another request.
pub(crate) async fn fetch_profile(
    dir: &Path,
    node: &mut Node,
    peer_id: &str,
) -> Result<dyapp_profile::VerifiedProfile, CoreError> {
    let scores = dyapp_client::contact_verification::scores(dir).map_err(failed)?;
    let mut scores = scores.lock().await;
    dyapp_client::profiles::newest(&mut scores, std::slice::from_mut(node), peer_id)
        .await
        .map_err(failed)
}

/// Sends the profile the search window holds, once it has ended, to up to [`SEARCH_NODES`]
/// search nodes `node` finds on `network`. Best effort: a profile no node took stays held.
pub(crate) async fn send_held(
    store: &Store,
    node: &mut Node,
    network: &Network,
    dir: &Path,
) -> Result<(), CoreError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(failed)?
        .as_secs();
    if store.due_search_profile(now).map_err(failed)?.is_none() {
        return Ok(());
    }
    let protocols = Arc::new(Protocols::new(&network.name).map_err(failed)?);
    let scores = dyapp_client::contact_verification::scores(dir).map_err(failed)?;
    let mut scores = scores.lock().await;
    let mut reached =
        search::connect_search_nodes_with_scores(node, protocols, SEARCH_NODES, &mut scores).await;
    let _ = search::publish_due_with_scores(store, &mut reached.nodes, &mut scores, now).await;
    Ok(())
}

/// Move selection circuits to half-open after an observed platform foreground resume.
///
/// # Errors
/// Returns runtime or poisoned shared-context failures; no network request is issued.
#[uniffi::export]
pub fn resume_network_selection() -> Result<(), CoreError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(failed)?;
    runtime
        .block_on(dyapp_client::contact_verification::resume_all())
        .map_err(failed)
}

/// Swift detached tasks run on 512 KiB stacks, too small for the network futures.
const NETWORK_STACK: usize = 16 << 20;

/// Run blocking network work on its own thread with a stack the futures fit in. Every FFI call
/// that dials needs this: building a swarm on a Swift task's stack ends in SIGBUS.
pub(crate) fn on_network_stack<T: Send>(
    work: impl FnOnce() -> Result<T, CoreError> + Send,
) -> Result<T, CoreError> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(NETWORK_STACK)
            .spawn_scoped(scope, work)
            .map_err(failed)?
            .join()
            .map_err(|_| CoreError::Failed("panicked".into()))?
    })
}

/// The saved draft, once the publish gate at today's date and its proof allow publishing it.
pub(crate) fn publishable_attempt(
    store: &Store,
    identity: &dyapp_identity::Identity,
    attested: bool,
) -> Result<ProfilePublication, CoreError> {
    let attempt = store
        .prepare_profile_publication(identity)
        .map_err(failed)?;
    validate_publication_attempt(&attempt, attested)?;
    Ok(attempt)
}

pub(crate) fn validate_publication_attempt(
    attempt: &ProfilePublication,
    attested: bool,
) -> Result<(), CoreError> {
    let draft = attempt.draft();
    if let Some(reason) = block_at(draft, attested, today()?) {
        return Err(CoreError::Failed(format!("blocked: {reason}")));
    }
    if draft.pow_bits < dyapp_profile::required_pow_bits() {
        return Err(CoreError::Failed("unsolved".into()));
    }
    Ok(())
}

/// Per-identity publisher network session; its calls block and run off the UI thread.
#[derive(uniffi::Object)]
pub struct ProfilePublisher {
    pub(crate) dir: PathBuf,
    pub(crate) runtime: tokio::runtime::Runtime,
    pub(crate) serial: Mutex<()>,
}

#[uniffi::export]
impl ProfilePublisher {
    /// Prepare a private Tokio runtime for this existing identity directory.
    #[uniffi::constructor]
    ///
    /// # Errors
    ///
    /// Returns an error if the identity directory is invalid or runtime creation fails.
    pub fn new(dir: String) -> Result<Arc<Self>, CoreError> {
        database(&dir)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(failed)?;
        Ok(Arc::new(Self {
            dir: dir.into(),
            runtime,
            serial: Mutex::new(()),
        }))
    }

    /// Verify that an active network answers; never uses the unactivated draft settings.
    ///
    /// # Errors
    ///
    /// Returns an error if the serialization lock is poisoned, active settings are
    /// absent or invalid, thread creation/execution fails, or no node answers.
    pub fn check_connection(&self) -> Result<(), CoreError> {
        let _serial = self.serial.lock().map_err(failed)?;
        let network = active_network(&self.dir)?;
        on_network_stack(|| {
            self.runtime
                .block_on(connect_at(&self.dir, &network))
                .map(|_| ())
        })
    }

    /// Publish solved editable fields through verified network directory authority.
    /// This does not enroll devices; session-aware clients use `ChatSession::publish_profile`.
    /// Any error leaves the saved draft available for retry.
    ///
    /// # Errors
    ///
    /// Returns an error if locking, storage, the age/attestation/proof gate, active
    /// settings, network execution, publication or search scheduling fails.
    /// Remote publication or local draft updates may already have succeeded.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn publish(
        &self,
        key: Arc<IdentityKey>,
        attested: bool,
    ) -> Result<ProfilePublished, CoreError> {
        let _serial = self.serial.lock().map_err(failed)?;
        let store = Store::open(&self.dir.join("client.db"), &key.identity).map_err(failed)?;
        let attempt = publishable_attempt(&store, &key.identity, attested)?;
        let network = active_network(&self.dir)?;
        let published = on_network_stack(|| {
            // The connection is Send but not Sync, so it moves to the network thread.
            let store = store;
            self.runtime.block_on(async {
                let mut node = connect_at(&self.dir, &network).await?;
                let scores = dyapp_client::contact_verification::scores(&self.dir)
                    .map_err(|error| failed(error.to_string()))?;
                let mut scores = scores.lock().await;
                let outcome = publish::publish_fields_prepared_with_scores(
                    &store,
                    &mut node,
                    &key.identity,
                    attempt,
                    &mut scores,
                )
                .await
                .map_err(failed)?;
                drop(scores);
                let published = outcome.published;
                send_held(&store, &mut node, &network, &self.dir).await?;
                store
                    .profile_publication_state(&key.identity, &published)
                    .map_err(failed)
            })
        })?;
        Ok(ProfilePublished::from_outcome(&published))
    }

    /// Hide the profile from search with a signed tombstone, sent once the search window has
    /// ended; the next publication shows it again. Without a node nothing changes.
    ///
    /// # Errors
    ///
    /// Returns an error if locking, storage, active settings, network execution,
    /// hiding or search scheduling fails. Local visibility updates may already
    /// be applied when a later step fails.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn hide(&self, key: Arc<IdentityKey>) -> Result<ProfileVisibility, CoreError> {
        let _serial = self.serial.lock().map_err(failed)?;
        let store = Store::open(&self.dir.join("client.db"), &key.identity).map_err(failed)?;
        let draft = store.profile_draft().map_err(failed)?.unwrap_or_default();
        let network = active_network(&self.dir)?;
        let hidden = on_network_stack(|| {
            // The connection is Send but not Sync, so it moves to the network thread.
            let store = store;
            self.runtime.block_on(async {
                let mut node = connect_at(&self.dir, &network).await?;
                let hidden = publish::hide(&store, &key.identity, &draft).map_err(failed)?;
                send_held(&store, &mut node, &network, &self.dir).await?;
                Ok(hidden)
            })
        })?;
        Ok(ProfileVisibility {
            version: hidden.version,
            hidden: true,
        })
    }

    /// Withdraw the profile with a signed tombstone before the identity is removed; a stored
    /// node takes it now and search nodes when the search window has ended. Without a node
    /// nothing changes, and the caller offers Retry or Remove anyway.
    ///
    /// # Errors
    ///
    /// Returns an error if locking, storage, active settings, network execution,
    /// tombstone publication/readback, or search scheduling fails. Remote and
    /// local updates may already be applied when a later step fails.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn withdraw(&self, key: Arc<IdentityKey>) -> Result<ProfileVisibility, CoreError> {
        let _serial = self.serial.lock().map_err(failed)?;
        let store = Store::open(&self.dir.join("client.db"), &key.identity).map_err(failed)?;
        let draft = store.profile_draft().map_err(failed)?.unwrap_or_default();
        let network = active_network(&self.dir)?;
        let removed = on_network_stack(|| {
            // The connection is Send but not Sync, so it moves to the network thread.
            let store = store;
            self.runtime.block_on(async {
                let mut node = connect_at(&self.dir, &network).await?;
                let scores = dyapp_client::contact_verification::scores(&self.dir)
                    .map_err(|error| failed(error.to_string()))?;
                let mut scores = scores.lock().await;
                let removed = publish::withdraw_with_scores(
                    &store,
                    &mut node,
                    &key.identity,
                    &draft,
                    &mut scores,
                )
                .await
                .map_err(failed)?;
                drop(scores);
                send_held(&store, &mut node, &network, &self.dir).await?;
                Ok(removed)
            })
        })?;
        Ok(ProfileVisibility {
            version: removed.version,
            hidden: true,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn published_result_never_substitutes_pending_fields_for_exact_readback() {
        let published = dyapp_profile::Profile {
            version: 4,
            name: "accepted".into(),
            ..Default::default()
        };
        let current = dyapp_profile::Profile {
            version: 5,
            name: "pending".into(),
            ..published.clone()
        };
        let result =
            ProfilePublished::from_outcome(&dyapp_client::store::ProfilePublicationOutcome {
                published,
                draft: current,
                hidden: true,
                pending: true,
            });
        assert_eq!(
            (result.draft.name.as_str(), result.version),
            ("accepted", 4)
        );
        assert_eq!(
            (result.current_draft.name.as_str(), result.current_version),
            ("pending", 5)
        );
        assert!(result.hidden && result.pending);
    }

    #[test]
    fn only_active_settings_can_supply_a_publisher_node() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = test_dir.path().join(format!("dyapp-ffi-publisher-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        let publisher = ProfilePublisher::new(dir.to_str().unwrap().to_owned()).unwrap();
        let network = Network {
            seeds: Vec::new(),
            name: String::new(),
        };
        network::save(&dir, Settings::Draft, &network).unwrap();
        assert_eq!(
            publisher.check_connection().unwrap_err().to_string(),
            "notConnected"
        );
        network::save(&dir, Settings::Active, &network).unwrap();
        assert_eq!(
            publisher.check_connection().unwrap_err().to_string(),
            "notConnected"
        );
        assert!(!dir.join("client.db").exists());
    }

    #[test]
    fn a_held_profile_no_search_node_takes_stays_held() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = test_dir.path().join(format!("dyapp-ffi-send-held-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        let key = IdentityKey::generate().unwrap();
        let store = Store::open(&dir.join("client.db"), &key.identity).unwrap();
        let (port, peer) = crate::network::tests::node();
        let network = Network {
            seeds: vec![format!("127.0.0.1:{port}/{peer}")],
            name: String::new(),
        };
        // Queue admission requires an authenticated same-owner profile.
        let record = dyapp_profile::Profile {
            version: 1,
            ..Default::default()
        }
        .sign(&key.identity);
        let held = on_network_stack(|| {
            let store = store;
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async {
                let mut node = connect_at(&dir, &network).await?;
                // Nothing held: nothing is sent.
                send_held(&store, &mut node, &network, &dir).await?;
                store.hold_search_profile(&record).map_err(failed)?;
                // The node serves no search, so the profile waits for a later publish.
                send_held(&store, &mut node, &network, &dir).await?;
                // A held profile is sent on the given network, so its name must be valid.
                let invalid = Network {
                    name: " city".into(),
                    ..network.clone()
                };
                assert!(send_held(&store, &mut node, &invalid, &dir).await.is_err());
                store.due_search_profile(u64::MAX).map_err(failed)
            })
        });
        assert_eq!(held.unwrap(), Some(record));
    }

    #[test]
    fn hide_needs_a_node_and_keeps_the_draft_fields() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let (port, peer) = crate::network::tests::node();
        for (interests, canonical) in [
            (None, vec![]),
            (Some(vec![]), vec![]),
            (
                Some(vec!["  MuSiC  ".into(), "Cafe\u{301}".into()]),
                vec!["music".into(), "café".into()],
            ),
        ] {
            let key = IdentityKey::generate().unwrap();
            let dir = test_dir.path().join(key.peer_id());
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.to_str().unwrap().to_owned();
            let shown = ProfileVisibility {
                version: 0,
                hidden: false,
            };
            assert_eq!(
                profile_visibility(path.clone(), key.clone()).unwrap(),
                shown
            );
            assert!(!dir.join("client.db").exists());
            let draft = PublicProfileDraft {
                gender: 1,
                name: "Preserved name".into(),
                about: "Preserved draft".into(),
                interests,
                ..Default::default()
            };
            crate::save_profile_draft(path.clone(), key.clone(), draft.clone()).unwrap();
            // None is preserve-on-save input; loaded native drafts always expose Some.
            let saved = PublicProfileDraft {
                interests: Some(canonical),
                ..draft
            };
            assert_eq!(
                crate::load_profile_draft(path.clone(), key.clone()).unwrap(),
                Some(saved.clone())
            );
            let network = Network {
                seeds: vec![format!("127.0.0.1:{port}/{peer}")],
                name: String::new(),
            };
            assert_hide_preserves_saved_draft(path, key, saved, &shown, &network);
        }
    }

    fn assert_hide_preserves_saved_draft(
        path: String,
        key: Arc<IdentityKey>,
        saved: PublicProfileDraft,
        shown: &ProfileVisibility,
        network: &Network,
    ) {
        let publisher = ProfilePublisher::new(path.clone()).unwrap();
        assert_eq!(
            publisher.hide(key.clone()).unwrap_err().to_string(),
            "notConnected"
        );
        assert_eq!(
            &profile_visibility(path.clone(), key.clone()).unwrap(),
            shown
        );
        assert_eq!(
            crate::load_profile_draft(path.clone(), key.clone()).unwrap(),
            Some(saved.clone())
        );
        network::save(std::path::Path::new(&path), Settings::Active, network).unwrap();
        let hidden = ProfileVisibility {
            version: 1,
            hidden: true,
        };
        assert_eq!(publisher.hide(key.clone()).unwrap(), hidden);
        assert_eq!(
            profile_visibility(path.clone(), key.clone()).unwrap(),
            hidden
        );
        assert_eq!(crate::load_profile_draft(path, key).unwrap(), Some(saved));
    }

    #[test]
    fn withdraw_without_a_node_changes_nothing() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = test_dir.path().join(format!("dyapp-ffi-withdraw-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.to_str().unwrap().to_owned();
        let key = IdentityKey::generate().unwrap();
        let publisher = ProfilePublisher::new(path.clone()).unwrap();
        assert_eq!(
            publisher.withdraw(key.clone()).unwrap_err().to_string(),
            "notConnected"
        );
        assert_eq!(
            profile_visibility(path, key).unwrap(),
            ProfileVisibility {
                version: 0,
                hidden: false,
            }
        );
    }

    #[test]
    fn blocked_or_unconnected_publish_keeps_the_saved_draft() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = test_dir.path().join(format!("dyapp-ffi-publish-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        let key = IdentityKey::generate().unwrap();
        crate::save_profile_draft(
            dir.to_str().unwrap().to_owned(),
            key.clone(),
            PublicProfileDraft {
                gender: 1,
                ..Default::default()
            },
        )
        .unwrap();
        let publisher = ProfilePublisher::new(dir.to_str().unwrap().to_owned()).unwrap();
        let store = Store::open(&dir.join("client.db"), &key.identity).unwrap();
        let before = store.profile_draft().unwrap().unwrap();
        assert_eq!(
            publisher
                .publish(key.clone(), false)
                .unwrap_err()
                .to_string(),
            "blocked: notAttested"
        );
        assert_eq!(
            publisher
                .publish(key.clone(), true)
                .unwrap_err()
                .to_string(),
            "unsolved"
        );
        let mut solved = before.clone();
        solved.pow_bits = dyapp_profile::POW_BITS;
        store.save_profile_draft(&solved).unwrap();
        assert_eq!(
            publisher.publish(key, true).unwrap_err().to_string(),
            "notConnected"
        );
        assert_eq!(store.profile_draft().unwrap(), Some(solved));
    }
}
