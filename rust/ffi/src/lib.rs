//! Native exports: identity keys, MLS encryption, pair chats, photo previews and the bootstrap
//! seed check; the message queue, profiles and video are prototypes with explicit stubs.

use dyapp_video::VideoSession as RustVideoSession;
use std::sync::Arc;
use tokio::sync::RwLock;
use uniffi::Result;
use zeroize::Zeroizing;

#[cfg(target_os = "android")]
mod android;
#[cfg(all(debug_assertions, feature = "android-ui-fixtures"))]
mod android_dns;
#[cfg(all(debug_assertions, feature = "android-ui-fixtures"))]
pub use android_dns::{android_context_ready, android_dns_probe};
// Android generates its debug Kotlin bindings from the Linux host library.
#[cfg(all(debug_assertions, feature = "android-ui-fixtures"))]
mod android_sticker_test;
#[cfg(all(debug_assertions, feature = "android-ui-fixtures"))]
pub use android_sticker_test::{
    android_test_sticker_pair, android_test_sticker_pending, android_test_sticker_received,
    AndroidTestStickerEnvelope, AndroidTestStickerPair,
};
mod app_lock;
pub use app_lock::{
    AppLockStorageError, MobileAppLock, MobileAppLockEntry, MobileAppLockFormat, MobileAppLockMode,
    MobileAppLockStorage, MobilePinAttempt,
};
mod app_lock_timer;
pub use app_lock_timer::{MobileAppLockEvent, MobileAppLockSnapshot, MobileAppLockTimer};
mod client_updates;
pub use client_updates::{
    MobileClientUpdates, MobileUpdateAvailability, MobileUpdateCheck, MobileUpdateCheckFailure,
    MobileUpdateDelivery, MobileUpdateInterval, MobileUpdateNoticeAction, MobileUpdateOffer,
    MobileUpdatePlatform, MobileUpdateState, MobileUpdateTrigger,
};
mod chat_composer;
pub use chat_composer::{chat_composer_policy, ChatComposerPolicy};
mod chat_links;
pub use chat_links::{chat_link_hosts, ChatLinkHost};
mod groups;
pub use chats::group_invites::{GroupInvite, GroupJoinRequest};
pub use groups::{
    GroupCreation, GroupEventKind, GroupFeed, GroupMemberInput, GroupMemberView, GroupMentionView,
    GroupRole, GroupSource, GroupState, GroupSystemEvent, GroupView, GroupWrite,
};
mod chats;
pub use chats::{
    chat_photo_hours_left, eligible_profile_share_rows, mail_notice_line, new_chat_state_key,
    sticker_import_byte_limit, ChatBlock, ChatClearTarget, ChatDelivery, ChatForwardError,
    ChatForwardSource, ChatHistory, ChatItem, ChatLikeAttempt, ChatLikeState, ChatLikes,
    ChatListPreview, ChatMailNotice, ChatMailPass, ChatMediaCache, ChatMediaCacheEdit,
    ChatMediaCacheError, ChatMediaCacheResult, ChatMediaCacheSettings, ChatMessage, ChatNotice,
    ChatPhoto, ChatPhotoDownload, ChatPreviewBody, ChatRevocation, ChatRow, ChatSession, ChatState,
    ChatSticker, ChatStickerFrame, ChatStickerImage, ChatSubmission, ChatThread, ContactNoteError,
    ContactVerificationState, FavoriteError, ProfilePublicationReview, ProfileViewOpening,
    ReceivedProfileView, RecentStickerPickerEntry, RecentStickerPickerPage, SavedStickerFrame,
    SavedStickerPackEntry, SavedStickerPackImport, SavedStickerPackPage, SavedStickerPackState,
    SavedStickerPickerPage, StickerPackSaveAction, StickerPackSaveAttempt, StickerPackSaveControl,
    StickerPackSaveFailure, StickerPackSaveState, StickerPackSaveStatus, StickerPickerEntry,
};
#[cfg(feature = "ios-ui-fixtures")]
mod ios_ui_fixtures;
#[cfg(feature = "ios-ui-fixtures")]
pub use ios_ui_fixtures::{ios_employer_sample, seed_ios_place_profiles, seed_legacy_search_hide};
mod link_review;
pub use link_review::{
    LinkReviewChoice, LinkReviewError, LinkReviewField, LinkReviewPhoto, LinkReviewProfile,
    LinkReviewSaved, LinkReviewSnapshot, LinkReviewSource, MobileLinkRecovery,
    ProfileAdoptionReview,
};
mod local_collection;
pub use local_collection::{
    local_collection_page, LocalCollectionCursor, LocalCollectionEntry, LocalCollectionPage,
};
#[cfg(any(debug_assertions, feature = "ios-ui-fixtures"))]
mod mail_diagnostics;
#[cfg(any(debug_assertions, feature = "ios-ui-fixtures"))]
pub use mail_diagnostics::{enable_mail_diagnostics, MobileMailDiagnostics};
mod mls;
pub use mls::{MlsAdd, MlsDevice, MlsGroup, MlsNewGroup, MlsReceived};
mod network;
pub use network::{
    load_network, save_network_draft, CheckError, ConnectionCheck, NetworkFile, NetworkSettings,
    SeedRow,
};
mod network_attempt;
pub use network_attempt::ConnectionAttempt;
mod peer_photos;
pub use peer_photos::peer_photo_auto;
mod search_outbox;
pub use search_outbox::{MobileSearchOutbox, SearchOutboxStatus};
mod search_outboxes;
pub use search_outboxes::{MobileSearchOutboxes, SearchOutboxWake};
mod search_recovery;
pub use search_recovery::{
    MobileSearchRecovery, SearchRecoveryError, SearchRecoverySaved, SearchWithdrawalReview,
};
mod link_approval;
pub use link_approval::{device_link_code_status, MobileLinkApproval, MobileLinkCodeStatus};
mod link_receipt;
pub use link_receipt::{MobileLinkFailure, MobileLinkPhase, MobileLinkReceipt};
mod device_directory;
pub use device_directory::{
    MobileDeviceDirectory, MobileDeviceReadState, MobileDeviceRowSource, MobileDeviceSnapshot,
    MobileOwnDevice, MobileRevokedDevice,
};
mod slot_chat;
mod slot_keys;
pub use slot_keys::MobileSlotKeys;
mod slot_resolution;
pub use slot_resolution::{MobileSlotRecovery, MobileSlotResolution};
mod slot_removal;
pub use slot_removal::{identity_removal_allowed, MobileIdentityRemovalReview};
mod slot_link;
pub use slot_link::MobileLinkReceiver;
mod qr_matrix;
pub use qr_matrix::MobileQrMatrix;
mod slot_operation;
mod slot_stickers;
pub use slot_operation::MobileIdentityOperation;
mod slot_registry;
#[cfg(test)]
mod slot_registry_tests;
pub use slot_registry::{
    MobileIdentityRegistry, MobileSlot, MobileSlotLayout, MobileSlotSelection, MobileSlotState,
};
mod pin;
pub use pin::{
    app_pin_confirmation, app_pin_input, app_pin_ready, hash_app_pin, verify_app_pin,
    AppPinConfirmation,
};
mod profile_draft;
pub use profile_draft::{
    import_profile_draft, load_profile_draft, save_profile_draft, PublicProfileDraft,
};
mod contact_names;
pub use contact_names::ContactNameView;
mod profile_link;
pub use profile_link::{profile_link_peer, profile_link_text};
mod safety;
pub use safety::{
    safety_number_text, safety_qr_frame_size, safety_qr_matrix, safety_qr_payload, scan_safety_qr,
    SafetyQrFrameSize, SafetyQrScan,
};
mod profile_network;
pub use profile_network::{
    profile_visibility, resume_network_selection, ProfilePublished, ProfilePublisher,
    ProfileVisibility,
};
mod profile_photo_edits;
pub use profile_photo_edits::{
    edit_profile_photos, profile_photo_snapshot, ProfilePhotoEdit, ProfilePhotoEditError,
    ProfilePhotoSnapshot,
};
mod profile_photos;
pub use profile_photos::{
    add_profile_photo, add_profile_photo_snapshot, move_profile_photo, profile_photo,
    profile_photos, remove_profile_photo,
};
mod profile_publish;
pub use profile_publish::{profile_publish_block, ProfileSolve, ProfileWorkStep};
mod editor_input;
pub use editor_input::{
    append_profile_interests, parse_profile_height, parse_profile_interests, parse_profile_seeking,
    profile_interest_limits, ParsedProfileSeeking, ProfileInterestLimits,
};
mod birth_input;
pub use birth_input::{parse_profile_birth_parts, valid_profile_birth_parts};
mod search_input;
pub use search_input::{
    search_filter_conditions, search_range_conditions, search_visible_fields, SearchRangeInputs,
};
mod search_employer;
pub use search_employer::{
    search_employer_filter, search_excluded_employers, search_pasted_employer_names,
    SearchEmployerMode,
};
mod search_choices;
pub use search_choices::{
    search_checked_choice_conditions, search_choice_conditions, SearchChoiceInputs,
};
mod profile_search;
pub use profile_search::{
    FoundProfile, MobileProfileSearchPage, MobileProfileSearchPages, ProfileSearchFailure,
    ProfileSearchResult, ProfileSearcher, SearchCondition, SearchEmployer, SearchOp,
};
mod photo_prepare;
pub use photo_prepare::{
    photo_decode_plan, photo_picked_byte_limit, prepare_photo_pixels, profile_photo_limit,
    PhotoDecodePlan, PhotoPreparationError, PhotoPurpose, PreparedPhotoData,
};
mod preview;
pub use preview::{
    check_preview, decode_profile_original, make_preview, network_metered, set_network_metered,
    Rgba,
};
mod strip;
pub use strip::strip_metadata;

// Public FFI interface for Swift/Kotlin
// Minimal surface: peer operations, key management, message/video

/// Caller-supplied peer label; this object does not open a network connection.
#[derive(Clone, uniffi::Object)]
pub struct PeerConnection {
    id: String,
}

#[uniffi::export]
impl PeerConnection {
    /// Stores the label without validating it as a peer ID.
    #[uniffi::constructor]
    #[must_use]
    pub fn new(peer_id: String) -> Arc<Self> {
        Arc::new(Self { id: peer_id })
    }

    /// Returns a copy of the stored label.
    #[must_use]
    pub fn get_id(&self) -> String {
        self.id.clone()
    }
}

/// Messaging placeholder; no queue, encryption or delivery is implemented here.
#[derive(Clone, uniffi::Object)]
pub struct MessageService {}

#[uniffi::export]
impl MessageService {
    /// Creates the stateless messaging placeholder.
    #[uniffi::constructor]
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self {})
    }

    /// Ignores the text and returns a status string; nothing is queued or sent.
    ///
    /// # Errors
    ///
    /// This placeholder currently always returns `Ok`; it does not send or queue data.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn send_message(&self, peer_id: String, text: String) -> Result<String, CoreError> {
        let _ = text;
        Ok(format!("Message queued to {peer_id}"))
    }

    /// Returns zero; there is no backing queue.
    #[must_use]
    pub fn queue_size(&self) -> i32 {
        0
    }
}

/// Lazy WebRTC session whose synchronous methods block on a private Tokio runtime.
#[derive(Clone, uniffi::Object)]
pub struct VideoSession {
    inner: Arc<RwLock<Option<RustVideoSession>>>,
    runtime: Arc<tokio::runtime::Runtime>,
}

#[uniffi::export]
impl VideoSession {
    /// Creates the private runtime; the WebRTC session is not initialized yet.
    ///
    /// # Errors
    ///
    /// Returns an error if creating the private Tokio runtime fails.
    #[uniffi::constructor]
    pub fn new() -> Result<Arc<Self>, CoreError> {
        let runtime = tokio::runtime::Runtime::new()
            .map_err(|e| CoreError::Failed(format!("Failed to create runtime: {e}")))?;

        Ok(Arc::new(Self {
            inner: Arc::new(RwLock::new(None)),
            runtime: Arc::new(runtime),
        }))
    }

    /// Initializes the inner session if absent and returns its SDP offer.
    ///
    /// # Errors
    ///
    /// Returns an error if session initialization or SDP offer creation fails.
    pub fn create_offer(&self) -> Result<String, CoreError> {
        self.runtime.block_on(async {
            self.initialized()
                .await?
                .as_ref()
                .ok_or_else(|| CoreError::Failed("Failed to create session".to_string()))?
                .create_offer()
                .await
                .map_err(|e| CoreError::Failed(format!("{e:?}")))
        })
    }

    /// Callee side: initializes the inner session if absent and applies the caller's SDP offer,
    /// then queued ICE candidates.
    ///
    /// # Errors
    ///
    /// Returns an error if session initialization, remote SDP validation/application,
    /// or applying queued ICE candidates fails.
    pub fn set_remote_offer(&self, sdp: String) -> Result<(), CoreError> {
        self.runtime.block_on(async {
            self.initialized()
                .await?
                .as_ref()
                .ok_or_else(|| CoreError::Failed("Failed to create session".to_string()))?
                .set_remote_offer(sdp)
                .await
                .map_err(|e| CoreError::Failed(format!("{e:?}")))
        })
    }

    /// Returns the SDP answer to the offer applied by `set_remote_offer`.
    ///
    /// # Errors
    ///
    /// Returns an error if no session is initialized or SDP answer creation fails.
    pub fn create_answer(&self) -> Result<String, CoreError> {
        self.runtime.block_on(async {
            let session_guard = self.inner.read().await;
            if let Some(session) = session_guard.as_ref() {
                session
                    .create_answer()
                    .await
                    .map_err(|e| CoreError::Failed(format!("{e:?}")))
            } else {
                Err(CoreError::Failed("Session not initialized".to_string()))
            }
        })
    }

    /// Applies the remote SDP answer, then queued ICE candidates, to the connection.
    ///
    /// # Errors
    ///
    /// Returns an error if no session is initialized or applying the answer or
    /// queued ICE candidates fails.
    pub fn receive_answer(&self, sdp: String) -> Result<(), CoreError> {
        self.runtime.block_on(async {
            let session_guard = self.inner.read().await;
            if let Some(session) = session_guard.as_ref() {
                session
                    .receive_answer(sdp)
                    .await
                    .map_err(|e| CoreError::Failed(format!("{e:?}")))
            } else {
                Err(CoreError::Failed("Session not initialized".to_string()))
            }
        })
    }

    /// Advances the initialized session from offer-created to offer-sent.
    ///
    /// # Errors
    ///
    /// Returns an error if no session is initialized or its state cannot advance.
    pub fn mark_offer_sent(&self) -> Result<(), CoreError> {
        self.runtime.block_on(async {
            let session_guard = self.inner.read().await;
            if let Some(session) = session_guard.as_ref() {
                session
                    .mark_offer_sent()
                    .await
                    .map_err(|e| CoreError::Failed(format!("{e:?}")))
            } else {
                Err(CoreError::Failed("Session not initialized".to_string()))
            }
        })
    }

    /// Closes the initialized inner session; the wrapper remains allocated.
    ///
    /// # Errors
    ///
    /// Returns an error if no session is initialized or closing it fails.
    pub fn end_session(&self) -> Result<(), CoreError> {
        self.runtime.block_on(async {
            let session_guard = self.inner.read().await;
            if let Some(session) = session_guard.as_ref() {
                session
                    .close()
                    .await
                    .map_err(|e| CoreError::Failed(format!("{e:?}")))
            } else {
                Err(CoreError::Failed("Session not initialized".to_string()))
            }
        })
    }

    /// Returns the initialized inner session's UUID, or an initialization error.
    ///
    /// # Errors
    ///
    /// Returns an error if no session is initialized.
    pub fn get_session_id(&self) -> Result<String, CoreError> {
        self.runtime.block_on(async {
            let session_guard = self.inner.read().await;
            if let Some(session) = session_guard.as_ref() {
                Ok(session.session_id().to_string())
            } else {
                Err(CoreError::Failed("Session not initialized".to_string()))
            }
        })
    }
}

impl VideoSession {
    /// The inner session, created on first use.
    async fn initialized(
        &self,
    ) -> Result<tokio::sync::RwLockWriteGuard<'_, Option<RustVideoSession>>, CoreError> {
        let mut session_guard = self.inner.write().await;
        if session_guard.is_none() {
            *session_guard = Some(
                RustVideoSession::new()
                    .await
                    .map_err(|error| CoreError::Failed(error.to_string()))?,
            );
        }
        Ok(session_guard)
    }
}

/// Error returned by every fallible export; the message may echo internal state.
#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum CoreError {
    /// Operation-specific failure text, without a stable machine-readable code.
    #[error("{0}")]
    Failed(String),
}

/// A failed [`KeyStore`] call. Unlike the flat `CoreError`, it can be thrown by the app.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum WrapError {
    /// The keystore's reason, for logs; it must not contain key material.
    #[error("{reason}")]
    Failed {
        /// The keystore's reason.
        reason: String,
    },
}

/// The app threw something other than a `WrapError`.
impl From<uniffi::UnexpectedUniFFICallbackError> for WrapError {
    fn from(error: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Failed {
            reason: error.reason,
        }
    }
}

impl From<WrapError> for CoreError {
    fn from(error: WrapError) -> Self {
        Self::Failed(error.to_string())
    }
}

/// The platform keystore (Android Keystore, Keychain, Secret Service, DPAPI), implemented by
/// the app: it encrypts with a key that never leaves the keystore.
#[uniffi::export(with_foreign)]
pub trait KeyStore: Send + Sync {
    /// Encrypts a secret key; the app persists the result.
    ///
    /// # Errors
    ///
    /// Returns an error if the platform keystore cannot encrypt the secret.
    fn wrap(&self, secret: Vec<u8>) -> Result<Vec<u8>, WrapError>;
    /// Decrypts what `wrap` returned.
    ///
    /// # Errors
    ///
    /// Returns an error if the platform keystore cannot decrypt the blob.
    fn unwrap(&self, wrapped: Vec<u8>) -> Result<Vec<u8>, WrapError>;
}

/// Payload bytes of dyapp protocols, without transport, encryption or gossip control overhead.
#[derive(Clone, uniffi::Record)]
pub struct ClientTraffic {
    /// Bytes received.
    pub received: u64,
    /// Bytes sent.
    pub sent: u64,
}

/// Totals of this process's client swarms; `None` until the first one starts.
#[uniffi::export]
#[must_use]
pub fn client_traffic() -> Option<ClientTraffic> {
    dyapp_client::traffic().map(|[received, sent]| ClientTraffic { received, sent })
}

/// An Ed25519 identity or device key; its secret leaves Rust only through a [`KeyStore`].
#[derive(uniffi::Object)]
pub struct IdentityKey {
    identity: dyapp_identity::Identity,
}

#[uniffi::export]
impl IdentityKey {
    /// A new key from the OS random number generator.
    ///
    /// # Errors
    ///
    /// Returns an error if the operating system cannot provide secret key bytes.
    #[uniffi::constructor]
    pub fn generate() -> Result<Arc<Self>, CoreError> {
        let identity = dyapp_identity::Identity::try_generate()
            .map_err(|error| CoreError::Failed(error.to_string()))?;
        Ok(Arc::new(Self { identity }))
    }

    /// The key that `store` unwraps from `wrapped`, a blob from [`IdentityKey::wrap`].
    #[uniffi::constructor]
    ///
    /// # Errors
    ///
    /// Returns an error if the platform keystore cannot unwrap the blob or the
    /// unwrapped secret is not exactly 32 bytes.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn unwrap(store: Arc<dyn KeyStore>, wrapped: Vec<u8>) -> Result<Arc<Self>, CoreError> {
        let secret = Zeroizing::new(store.unwrap(wrapped)?);
        let secret: &[u8; 32] = secret
            .as_slice()
            .try_into()
            .map_err(|_| CoreError::Failed("unwrapped key is not 32 bytes".to_string()))?;
        Ok(Arc::new(Self {
            identity: dyapp_identity::Identity::from_secret(secret),
        }))
    }

    /// The secret encrypted by `store`, for the app to persist.
    ///
    /// # Errors
    ///
    /// Returns an error if the platform keystore cannot encrypt the identity secret.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn wrap(&self, store: Arc<dyn KeyStore>) -> Result<Vec<u8>, CoreError> {
        // shortcut: owned FFI/managed buffers are freed, not guaranteed wiped;
        // revisit the callback contract if borrowed wipeable buffers become supported.
        Ok(store.wrap(self.identity.secret().to_vec())?)
    }

    /// Hex SHA-256 of the public key.
    #[must_use]
    pub fn peer_id(&self) -> String {
        self.identity.peer_id()
    }

    /// The Ed25519 public key bytes.
    #[must_use]
    pub fn public_key(&self) -> Vec<u8> {
        self.identity.public_key().to_vec()
    }
}

/// One localized picker choice for a closed public profile scale.
#[derive(Clone, uniffi::Record)]
pub struct ProfileChoice {
    /// Wire value; zero is intentionally absent.
    pub code: u32,
    /// Stable key that clients translate for display.
    pub key: String,
}

/// A public profile scale supplied by the shared profile core.
#[derive(Clone, uniffi::Record)]
pub struct ProfileScale {
    /// Protobuf field number.
    pub field: u32,
    /// Stable field name.
    pub key: String,
    /// Whether the scale permits range search.
    pub ordered: bool,
    /// Choices in display order.
    pub choices: Vec<ProfileChoice>,
}

/// Shared profile picker vocabulary for native clients.
#[uniffi::export]
#[must_use]
pub fn profile_scales() -> Vec<ProfileScale> {
    dyapp_profile::SCALES
        .iter()
        .map(|scale| ProfileScale {
            field: scale.field,
            key: scale.key.to_string(),
            ordered: scale.ordered,
            choices: scale
                .options
                .iter()
                .map(|choice| ProfileChoice {
                    code: choice.code,
                    key: choice.key.to_string(),
                })
                .collect(),
        })
        .collect()
}

/// Shared validation and inclusive age bounds for independently optional public birth parts.
#[derive(Clone, uniffi::Record)]
pub struct BirthAssessment {
    /// False when no Gregorian date can match the supplied parts.
    pub valid: bool,
    /// Youngest possible age on the caller's UTC date; absent without a year or valid range.
    pub youngest: Option<u32>,
    /// Oldest possible age on the caller's UTC date; absent without a year or valid range.
    pub oldest: Option<u32>,
}

/// Assess exactly the supplied parts; no missing year, month or day is invented.
#[uniffi::export]
///
/// # Errors
///
/// Returns an error if `today_unix_days` cannot be represented as a supported UTC date.
pub fn assess_birth_parts(
    year: Option<u32>,
    month: Option<u32>,
    day: Option<u32>,
    today_unix_days: u64,
) -> Result<BirthAssessment, CoreError> {
    let today = dyapp_profile::CivilDate::from_unix_days(today_unix_days)
        .ok_or_else(|| CoreError::Failed("invalid UTC date".into()))?;
    let profile = dyapp_profile::Profile {
        birth_year: year,
        birth_month: month,
        birth_day: day,
        ..Default::default()
    };
    let valid = profile.valid_birth_parts();
    let ages = valid.then(|| profile.possible_age_range(today)).flatten();
    Ok(BirthAssessment {
        valid,
        youngest: ages.map(|(youngest, _)| youngest),
        oldest: ages.map(|(_, oldest)| oldest),
    })
}

/// A profile place named in the UI language.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Place {
    /// `GeoNames` ID, the profile `place` value in decimal.
    pub id: u32,
    /// Place name.
    pub name: String,
    /// First-level region, empty when unknown.
    pub region: String,
}

impl From<dyapp_client::places::Place> for Place {
    fn from(p: dyapp_client::places::Place) -> Self {
        Self {
            id: p.id,
            name: p.name,
            region: p.region,
        }
    }
}

/// The place `id` of `country` named in `lang` (`ru`, else English); none outside the picker set.
#[uniffi::export]
#[must_use]
#[expect(
    clippy::needless_pass_by_value,
    reason = "UniFFI lifts owned arguments across the native language boundary"
)]
pub fn place_name(country: String, id: u32, lang: String) -> Option<Place> {
    dyapp_client::places::place(&country, id, &lang).map(Place::from)
}

/// At most `limit` places of `country` whose English or Russian name starts with `prefix`,
/// largest first.
#[uniffi::export]
#[must_use]
#[expect(
    clippy::needless_pass_by_value,
    reason = "UniFFI lifts owned arguments across the native language boundary"
)]
pub fn search_places(country: String, prefix: String, lang: String, limit: u32) -> Vec<Place> {
    dyapp_client::places::search(&country, &prefix, &lang, limit as usize)
        .into_iter()
        .map(Place::from)
        .collect()
}

/// The countries the place picker offers, as ISO codes in code order.
#[uniffi::export]
#[must_use]
pub fn place_countries() -> Vec<String> {
    dyapp_client::places::countries()
        .into_iter()
        .map(String::from)
        .collect()
}

/// Lowers the node-ID proof of work this process requires of nodes, for a test network whose
/// nodes carry cheap IDs; nodes below the default are otherwise skipped.
#[uniffi::export]
pub fn set_test_node_id_pow_bits(bits: u32) {
    dyapp_p2p_net::set_id_pow_bits(bits);
}

/// Lowers the profile proof of work this process computes and requires of search hits, for a
/// test network whose node has the same minimum; the full proof takes minutes on a slow runner.
#[uniffi::export]
pub fn set_test_profile_pow_bits(bits: u32) {
    dyapp_profile::set_required_pow_bits(bits);
}

/// Profile placeholder; it does not read or persist user data.
#[derive(Clone, uniffi::Object)]
pub struct ProfileService {}

#[uniffi::export]
impl ProfileService {
    /// Creates the stateless profile placeholder.
    #[uniffi::constructor]
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self {})
    }

    /// Returns the constant placeholder ID, unknown birth date and unverified status.
    ///
    /// # Errors
    ///
    /// This placeholder currently always returns `Ok` with fixed fields.
    pub fn get_profile(&self) -> Result<UserProfile, CoreError> {
        Ok(UserProfile {
            user_id: "placeholder".to_string(),
            birth_year: None,
            birth_month: None,
            birth_day: None,
            verified: false,
        })
    }

    /// Accepts and discards both arguments; no profile field is changed.
    ///
    /// # Errors
    ///
    /// This placeholder currently always returns `Ok` without persisting changes.
    pub fn update_field(&self, field: String, value: String) -> Result<(), CoreError> {
        let _ = (field, value);
        Ok(())
    }
}

/// Native-facing profile fields, currently populated by the placeholder service.
#[derive(Clone, uniffi::Record)]
pub struct UserProfile {
    /// User label; the placeholder service returns `placeholder`.
    pub user_id: String,
    /// Public birth year, if shared by the owner.
    pub birth_year: Option<u32>,
    /// Public birth month, if shared by the owner.
    pub birth_month: Option<u32>,
    /// Public birth day, if shared by the owner.
    pub birth_day: Option<u32>,
    /// Verification flag; the placeholder service returns false.
    pub verified: bool,
}

#[cfg(test)]
#[uniffi::export]
fn panic_fixture() {
    panic!("UniFFI panic boundary fixture");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exported_panics_are_unexpected_errors() {
        let mut status = uniffi::RustCallStatus::default();
        uniffi_dyapp_ffi_fn_func_panic_fixture(&mut status);
        assert_eq!(status.code, uniffi::RustCallStatusCode::UnexpectedError);
        // SAFETY: the completed failed export transferred one owned error buffer to the caller.
        let buffer = unsafe { std::mem::ManuallyDrop::take(&mut status.error_buf) };
        let message = String::from_utf8(buffer.destroy_into_vec()).unwrap_or_default();
        assert!(
            message.contains("UniFFI panic boundary fixture"),
            "{message}"
        );
    }

    #[test]
    fn birth_assessment_keeps_optional_parts_and_rejects_impossible_dates() {
        let empty = assess_birth_parts(None, None, None, 0).unwrap();
        assert!(empty.valid);
        assert_eq!((empty.youngest, empty.oldest), (None, None));

        let yearless_leap_day = assess_birth_parts(None, Some(2), Some(29), 0).unwrap();
        assert!(yearless_leap_day.valid);
        assert_eq!(
            (yearless_leap_day.youngest, yearless_leap_day.oldest),
            (None, None)
        );

        let year_only = assess_birth_parts(Some(1950), None, None, 0).unwrap();
        assert!(year_only.valid);
        assert_eq!((year_only.youngest, year_only.oldest), (Some(19), Some(20)));

        let impossible = assess_birth_parts(Some(1900), Some(2), Some(29), 0).unwrap();
        assert!(!impossible.valid);
        assert_eq!((impossible.youngest, impossible.oldest), (None, None));
    }

    #[test]
    fn test_node_id_pow_reaches_the_network_layer() {
        set_test_node_id_pow_bits(8);
        assert_eq!(dyapp_p2p_net::id_pow_bits(), 8);
        set_test_node_id_pow_bits(dyapp_p2p_net::ID_POW_BITS);
        assert_eq!(dyapp_p2p_net::id_pow_bits(), dyapp_p2p_net::ID_POW_BITS);
    }

    #[test]
    fn test_profile_pow_reaches_the_profile_crate() {
        set_test_profile_pow_bits(4);
        assert_eq!(dyapp_profile::required_pow_bits(), 4);
        set_test_profile_pow_bits(dyapp_profile::POW_BITS);
        assert_eq!(dyapp_profile::required_pow_bits(), dyapp_profile::POW_BITS);
    }

    #[test]
    fn places_are_named_and_found_through_the_core() {
        let berlin = place_name("DE".into(), 2_950_159, "ru".into()).expect("Berlin");
        assert_eq!(berlin.name, "Берлин");
        let found = search_places("DE".into(), "ber".into(), "en".into(), 3);
        assert_eq!(found.len(), 3);
        assert_eq!((found[0].id, found[0].name.as_str()), (berlin.id, "Berlin"));
        let countries = place_countries();
        assert!(countries.contains(&"DE".to_string()));
        assert!(countries.windows(2).all(|pair| pair[0] < pair[1]));
    }

    /// XOR with a fixed byte: stands in for the platform keystore.
    struct TestStore;

    impl KeyStore for TestStore {
        fn wrap(&self, secret: Vec<u8>) -> Result<Vec<u8>, WrapError> {
            Ok(secret.iter().map(|byte| byte ^ 0x5a).collect())
        }

        fn unwrap(&self, wrapped: Vec<u8>) -> Result<Vec<u8>, WrapError> {
            self.wrap(wrapped)
        }
    }

    /// A keystore whose key is gone.
    struct LostStore;

    impl KeyStore for LostStore {
        fn wrap(&self, _: Vec<u8>) -> Result<Vec<u8>, WrapError> {
            Err(WrapError::Failed {
                reason: "no key".to_string(),
            })
        }

        fn unwrap(&self, wrapped: Vec<u8>) -> Result<Vec<u8>, WrapError> {
            self.wrap(wrapped)
        }
    }

    #[test]
    fn keystore_errors_reach_the_caller() {
        let store: Arc<dyn KeyStore> = Arc::new(LostStore);
        let error = IdentityKey::generate()
            .unwrap()
            .wrap(store.clone())
            .unwrap_err();
        assert_eq!(error.to_string(), "no key");
        assert!(IdentityKey::unwrap(store, vec![0; 32]).is_err());
    }

    #[test]
    fn wrapped_key_unwraps_to_the_same_peer_id() {
        let store: Arc<dyn KeyStore> = Arc::new(TestStore);
        let key = IdentityKey::generate().unwrap();
        let wrapped = key.wrap(store.clone()).unwrap();
        assert_eq!(wrapped.len(), 32);
        assert_ne!(wrapped, key.identity.secret().to_vec());
        let opened = IdentityKey::unwrap(store, wrapped).unwrap();
        assert_eq!(opened.peer_id(), key.peer_id());
        assert_eq!(opened.public_key(), key.public_key());
    }

    #[test]
    fn video_sessions_exchange_an_offer_and_an_answer() {
        let initiator = VideoSession::new().unwrap();
        let responder = VideoSession::new().unwrap();
        assert!(responder.create_answer().is_err());
        responder
            .set_remote_offer(initiator.create_offer().unwrap())
            .unwrap();
        let answer = responder.create_answer().unwrap();
        initiator.mark_offer_sent().unwrap();
        initiator.receive_answer(answer).unwrap();
        assert!(responder.set_remote_offer("v=0".to_string()).is_err());
    }

    #[test]
    fn unwrap_rejects_a_key_of_the_wrong_length() {
        let store: Arc<dyn KeyStore> = Arc::new(TestStore);
        for wrapped in [vec![], vec![0; 31], vec![0; 33]] {
            assert!(IdentityKey::unwrap(store.clone(), wrapped).is_err());
        }
    }
}

// Generated UniFFI scaffolding has large metadata const arrays.
mod scaffolding {
    #![expect(
        clippy::large_const_arrays,
        reason = "generated UniFFI metadata is emitted as large const arrays"
    )]
    include!(concat!(env!("OUT_DIR"), "/dyapp.uniffi.rs"));
}
pub use scaffolding::*;
