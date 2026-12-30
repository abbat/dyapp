//! End-to-end encryption with MLS (RFC 9420) through openmls, see ADR 0005.
//!
//! A device signs its MLS messages with its own Ed25519 key. The identity key certifies that key
//! in a [`DeviceCertificate`](dyapp_profile::DeviceCertificate), and the signed certificate is the
//! device's MLS basic credential, so any member checks the chain from a leaf to its owner's Peer
//! ID. Every check also needs the certificate in the owner's newest profile the caller holds, so a
//! device the owner dropped from the list (lost or replaced) can no longer join, commit or send.

use dyapp_identity::{Domain, Identity, SignedRecord};
use dyapp_profile::{DeviceCertificate, VerifiedProfile};
use openmls::framing::errors::{MessageDecryptionError, SecretTreeError};
use openmls::prelude::tls_codec::{Deserialize as _, Serialize as _};
use openmls::prelude::*;
use openmls_traits::storage::StorageProvider as _;
use prost::Message as _;
use sew_mls_crypto::{MlsProvider, SignatureKeyPair};
use zeroize::Zeroizing;

#[path = "mls/authorization.rs"]
mod authorization;
#[path = "mls/key_package.rs"]
mod key_package;
#[path = "mls/metadata.rs"]
mod metadata;
pub use metadata::{
    GroupMemberMetadata, GroupMetadata, GroupRole, GroupSource, GroupState,
    GROUP_METADATA_EXTENSION, GROUP_PERMISSIONS_MASK, MAX_GROUP_MEMBERS, MAX_GROUP_METADATA_BYTES,
    PERMISSION_ADD_MEMBERS, PERMISSION_BAN, PERMISSION_CHANGE_ROLES, PERMISSION_EDIT_INFO,
    PERMISSION_MANAGE_LINKS, PERMISSION_PIN, PERMISSION_REMOVE_MEMBERS,
};

/// The only suite accepted, `MLS_128_DHKEMX25519_AES128GCM_SHA256_Ed25519` (0x0001).
pub const CIPHERSUITE: Ciphersuite = Ciphersuite::MLS_128_DHKEMX25519_AES128GCM_SHA256_Ed25519;
/// How long a new `KeyPackage` stays valid.
pub const KEY_PACKAGE_LIFETIME_SECONDS: u64 = 30 * 86_400;
// openmls starts a lifetime an hour in the past for clock skew.
const LIFETIME_MARGIN_SECONDS: u64 = 3_600;
const STATE_NONCE_LEN: usize = 12;
// Binds a sealed state to its purpose and format.
const STATE_AAD: &[u8] = b"dyapp mls device state v1";

/// Why an MLS operation or an incoming MLS message was rejected.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The `KeyPackage` or Welcome uses a suite other than [`CIPHERSUITE`].
    #[error("unsupported MLS ciphersuite")]
    Ciphersuite,
    /// A member's credential is not a device certificate for its MLS signature key.
    #[error("MLS credential does not chain to an identity")]
    Credential,
    /// The certificate is not in the profile given for the owner with this Peer ID: the device was
    /// dropped, or was linked after that profile. Only a newer profile tells them apart.
    #[error("device is not in its owner's current profile")]
    Revoked(String),
    /// The owner with this Peer ID has no profile among those given: fetch it and retry.
    #[error("owner's profile is not held")]
    UnknownOwner(String),
    /// The `KeyPackage` is valid for longer than [`KEY_PACKAGE_LIFETIME_SECONDS`].
    #[error("KeyPackage lifetime is too long")]
    Lifetime,
    /// A sealed state is damaged or was sealed under another key.
    #[error("sealed MLS state cannot be opened")]
    State,
    /// The bytes are not the expected kind of MLS message.
    #[error("unexpected MLS message")]
    Unexpected,
    /// The message's key was pruned after too many later messages were opened.
    #[error("MLS message is past the out-of-order window")]
    TooDistant,
    /// Group metadata is malformed, stale or bound to another group.
    #[error("invalid group metadata: {0}")]
    Metadata(&'static str),
    /// openmls rejected the message or failed; the text names the reason, never key bytes.
    #[error("MLS: {0}")]
    Mls(String),
}

pub(crate) fn mls(error: impl std::fmt::Display) -> Error {
    Error::Mls(error.to_string())
}

// The Peer ID behind a device certificate for `signature_key`, and the certificate.
fn certified(
    credential: &Credential,
    signature_key: &[u8],
) -> Result<(String, SignedRecord), Error> {
    let basic = BasicCredential::try_from(credential.clone()).map_err(|_| Error::Credential)?;
    let signed = SignedRecord::decode(basic.identity()).map_err(|_| Error::Credential)?;
    let peer_id = signed
        .verify(Domain::DeviceCertificate)
        .map_err(|_| Error::Credential)?;
    let certificate =
        DeviceCertificate::decode(signed.payload.as_slice()).map_err(|_| Error::Credential)?;
    if certificate.mls_signature_key != signature_key || signature_key == signed.public_key {
        return Err(Error::Credential);
    }
    Ok((peer_id, signed))
}

/// The device mailbox key a device certificate names.
fn device_key(certificate: &SignedRecord) -> Result<Vec<u8>, Error> {
    Ok(DeviceCertificate::decode(certificate.payload.as_slice())
        .map_err(|_| Error::Credential)?
        .device_key)
}

/// Checks that `credential` is a device certificate signed by an identity key for
/// `signature_key` and listed in that identity's profile in `profiles`, the newest the caller
/// holds; returns the identity's Peer ID.
///
/// # Errors
/// Returns [`Error::Credential`] for an invalid certificate or key binding,
/// [`Error::UnknownOwner`] if the owner's profile is absent, or [`Error::Revoked`]
/// if that profile no longer lists the certificate.
pub fn verify_member(
    credential: &Credential,
    signature_key: &[u8],
    profiles: &[VerifiedProfile],
) -> Result<String, Error> {
    let (peer_id, certificate) = certified(credential, signature_key)?;
    match profiles.iter().find(|owner| owner.peer_id == peer_id) {
        None => Err(Error::UnknownOwner(peer_id)),
        Some(owner) if owner.profile.devices.contains(&certificate) => Ok(peer_id),
        Some(_) => Err(Error::Revoked(peer_id)),
    }
}

/// Whether the owner's profile in `profiles` no longer lists this member. An owner with no profile
/// there says nothing: an empty cache must not empty a group.
fn dropped(credential: &Credential, signature_key: &[u8], profiles: &[VerifiedProfile]) -> bool {
    matches!(
        verify_member(credential, signature_key, profiles),
        Err(Error::Revoked(_))
    )
}

fn verify_leaf(leaf: &LeafNode, profiles: &[VerifiedProfile]) -> Result<String, Error> {
    verify_member(leaf.credential(), leaf.signature_key().as_slice(), profiles)
}

/// The group a protocol message is for, or `None` for anything else, such as a Welcome; the
/// group ID travels unencrypted in every MLS message.
///
/// # Errors
/// Returns [`Error::Mls`] if the bytes are not a valid TLS-encoded MLS message.
pub fn group_of(message: &[u8]) -> Result<Option<Vec<u8>>, Error> {
    let message = MlsMessageIn::tls_deserialize_exact(message).map_err(mls)?;
    Ok(message
        .try_into_protocol_message()
        .ok()
        .map(|message| message.group_id().as_slice().to_vec()))
}

/// The epoch a protocol message was sent in and whether it is a commit or proposal rather than
/// an application message, or `None` for anything else; both travel unencrypted.
///
/// # Errors
/// Returns [`Error::Mls`] if the bytes are not a valid TLS-encoded MLS message.
pub fn epoch_of(message: &[u8]) -> Result<Option<(u64, bool)>, Error> {
    let message = MlsMessageIn::tls_deserialize_exact(message).map_err(mls)?;
    Ok(message
        .try_into_protocol_message()
        .ok()
        .map(|message| (message.epoch().as_u64(), message.is_handshake_message())))
}

/// One device's MLS signature key and the private keys of its `KeyPackages` and groups, kept in
/// memory; [`Device::seal`] and [`Device::open`] carry them across restarts.
pub struct Device {
    provider: MlsProvider,
    signer: SignatureKeyPair,
    credential: CredentialWithKey,
    certificate: SignedRecord,
}

impl Device {
    /// A device with a new MLS signature key, certified by `identity` together with the device
    /// mailbox key `device_key` at `generation`.
    ///
    /// # Errors
    /// Returns [`Error::Mls`] if signature-key generation or storage fails.
    pub fn new(identity: &Identity, device_key: [u8; 32], generation: u64) -> Result<Self, Error> {
        let signer = SignatureKeyPair::new(CIPHERSUITE.signature_algorithm()).map_err(mls)?;
        let certificate = identity.sign(
            Domain::DeviceCertificate,
            DeviceCertificate {
                device_key: device_key.to_vec(),
                mls_signature_key: signer.public().to_vec(),
                generation,
            }
            .encode_to_vec(),
        );
        let provider = MlsProvider::default();
        signer.store(provider.storage()).map_err(mls)?;
        Ok(Self::from_parts(provider, signer, certificate))
    }

    fn from_parts(
        provider: MlsProvider,
        signer: SignatureKeyPair,
        certificate: SignedRecord,
    ) -> Self {
        let credential = CredentialWithKey {
            credential: BasicCredential::new(certificate.encode_to_vec()).into(),
            signature_key: signer.public().into(),
        };
        Self {
            provider,
            signer,
            credential,
            certificate,
        }
    }

    /// The whole MLS state (signature key, unused `KeyPackages`, every group) encrypted with
    /// ChaCha20-Poly1305 under `key`, a random secret the app keeps wrapped by the platform
    /// `KeyStore`. Persist it after every call that changes state and before sending what that
    /// call returned: an older state would reuse its message keys.
    ///
    /// # Errors
    /// Returns [`Error::Mls`] if a serialized field exceeds the length limit,
    /// storage cannot be read, nonce generation fails, or encryption fails.
    pub fn seal(&self, key: &[u8; 32]) -> Result<Vec<u8>, Error> {
        // Length-prefixed fields: the certificate, then each storage key and its value.
        let certificate = self.certificate.encode_to_vec();
        let entries = self.provider.storage().values.read().map_err(mls)?;
        let initial = certificate.len().checked_add(4).ok_or(Error::State)?;
        let capacity = entries
            .iter()
            .try_fold(initial, |size, (key, value)| {
                size.checked_add(8)?
                    .checked_add(key.len())?
                    .checked_add(value.len())
            })
            .ok_or(Error::State)?;
        // Reserve before writing so growth never leaves an older plaintext allocation behind.
        let mut state = Zeroizing::new(Vec::new());
        state.try_reserve_exact(capacity).map_err(mls)?;
        let mut push = |field: &[u8]| -> Result<(), Error> {
            state.extend_from_slice(&u32::try_from(field.len()).map_err(mls)?.to_be_bytes());
            state.extend_from_slice(field);
            Ok(())
        };
        push(&certificate)?;
        for (k, v) in entries.iter() {
            push(k)?;
            push(v)?;
        }
        drop(entries);
        let nonce: [u8; STATE_NONCE_LEN] = self.provider.rand().random_array().map_err(mls)?;
        let ciphertext = self
            .provider
            .crypto()
            .aead_encrypt(AeadType::ChaCha20Poly1305, key, &state, &nonce, STATE_AAD)
            .map_err(mls)?;
        Ok([nonce.as_slice(), &ciphertext].concat())
    }

    /// A fresh random key for [`Device::seal`].
    ///
    /// # Errors
    /// Returns [`Error::Mls`] if the random source cannot generate the key.
    pub fn state_key() -> Result<[u8; 32], Error> {
        MlsProvider::default().rand().random_array().map_err(mls)
    }

    /// The device that [`Device::seal`] wrote to `sealed` under `key`.
    ///
    /// # Errors
    /// Returns [`Error::State`] for failed authentication, truncated or malformed
    /// state, or a missing stored signing key. Returns [`Error::Mls`] if the
    /// restored storage cannot be written.
    pub fn open(sealed: &[u8], key: &[u8; 32]) -> Result<Self, Error> {
        let (nonce, ciphertext) = sealed
            .split_at_checked(STATE_NONCE_LEN)
            .ok_or(Error::State)?;
        let provider = MlsProvider::default();
        let state = Zeroizing::new(
            provider
                .crypto()
                .aead_decrypt(
                    AeadType::ChaCha20Poly1305,
                    key,
                    ciphertext,
                    nonce,
                    STATE_AAD,
                )
                .map_err(|_| Error::State)?,
        );
        let mut rest = state.as_slice();
        let mut fields = std::iter::from_fn(|| {
            let (length, tail) = rest.split_first_chunk::<4>()?;
            let (field, tail) =
                tail.split_at_checked(usize::try_from(u32::from_be_bytes(*length)).ok()?)?;
            rest = tail;
            Some(field)
        });
        let certificate = fields.next().ok_or(Error::State)?;
        let certificate = SignedRecord::decode(certificate).map_err(|_| Error::State)?;
        {
            let mut values = provider.storage().values.write().map_err(mls)?;
            while let Some(k) = fields.next() {
                let v = fields.next().ok_or(Error::State)?;
                values.insert(k.to_vec(), v.to_vec());
            }
        }
        if !rest.is_empty() {
            return Err(Error::State);
        }
        let public = DeviceCertificate::decode(certificate.payload.as_slice())
            .map_err(|_| Error::State)?
            .mls_signature_key;
        let signer = SignatureKeyPair::read(
            provider.storage(),
            &public,
            CIPHERSUITE.signature_algorithm(),
        )
        .ok_or(Error::State)?;
        Ok(Self::from_parts(provider, signer, certificate))
    }

    /// The signed certificate for the owner's profile device list.
    #[must_use]
    pub fn certificate(&self) -> &SignedRecord {
        &self.certificate
    }

    /// This device's mailbox key, as its certificate names it.
    ///
    /// # Errors
    /// Returns [`Error::Credential`] if the certificate payload cannot be decoded.
    pub fn device_key(&self) -> Result<Vec<u8>, Error> {
        device_key(&self.certificate)
    }

    /// A TLS-serialized `KeyPackage` valid for [`KEY_PACKAGE_LIFETIME_SECONDS`]. A single-use one
    /// is gone after its first Welcome; a last-resort one stays.
    ///
    /// # Errors
    /// Returns [`Error::Mls`] if `KeyPackage` construction, storage or TLS serialization fails.
    pub fn key_package(&self, last_resort: bool) -> Result<Vec<u8>, Error> {
        self.key_package_for(Lifetime::new(KEY_PACKAGE_LIFETIME_SECONDS), last_resort)
    }

    fn key_package_for(&self, lifetime: Lifetime, last_resort: bool) -> Result<Vec<u8>, Error> {
        let capabilities = Capabilities::builder()
            .extensions(vec![
                ExtensionType::LastResort,
                ExtensionType::Unknown(GROUP_METADATA_EXTENSION),
            ])
            .build();
        let mut builder = KeyPackage::builder()
            .key_package_lifetime(lifetime)
            .leaf_node_capabilities(capabilities);
        if last_resort {
            builder = builder.mark_as_last_resort();
        }
        builder
            .build(
                CIPHERSUITE,
                &self.provider,
                &self.signer,
                self.credential.clone(),
            )
            .map_err(mls)?
            .key_package()
            .tls_serialize_detached()
            .map_err(mls)
    }

    /// Starts a group with the devices behind `key_packages`; returns it with the Welcome to
    /// send them. Each `KeyPackage` must be valid, current, at most 30 days long, use
    /// [`CIPHERSUITE`] and carry a credential [`verify_member`] accepts with `profiles`.
    ///
    /// # Errors
    /// Returns credential, owner, ciphersuite or lifetime errors for rejected
    /// `KeyPackages`. Returns [`Error::Mls`] for package decoding/validation, group
    /// creation, member addition, commit merge or Welcome serialization failures.
    pub fn create_group(
        &self,
        key_packages: &[Vec<u8>],
        profiles: &[VerifiedProfile],
    ) -> Result<(Group, Vec<u8>), Error> {
        let packages = key_packages
            .iter()
            .map(|bytes| self.verify_key_package(bytes, profiles))
            .collect::<Result<Vec<_>, _>>()?;
        let extensions = metadata::required_capabilities()?;
        let config = MlsGroupCreateConfig::builder()
            .ciphersuite(CIPHERSUITE)
            .use_ratchet_tree_extension(true)
            .with_group_context_extensions(extensions)
            .build();
        let mut group = MlsGroup::new(
            &self.provider,
            &self.signer,
            &config,
            self.credential.clone(),
        )
        .map_err(mls)?;
        let (_commit, welcome, _info) = group
            .add_members(&self.provider, &self.signer, &packages)
            .map_err(mls)?;
        group.merge_pending_commit(&self.provider).map_err(mls)?;
        Ok((Group { group }, welcome.to_bytes().map_err(mls)?))
    }

    /// Creates a group and its first epoch-versioned metadata Commit.
    ///
    /// # Errors
    /// Returns the same errors as [`Self::create_group`] and [`Group::set_metadata`].
    pub fn create_group_with_metadata(
        &self,
        key_packages: &[Vec<u8>],
        profiles: &[VerifiedProfile],
        metadata: impl FnOnce(&Group) -> Result<GroupMetadata, Error>,
    ) -> Result<(Group, Vec<u8>, Vec<u8>), Error> {
        let (mut group, welcome) = self.create_group(key_packages, profiles)?;
        let commit = group.set_metadata(self, &metadata(&group)?)?;
        Ok((group, welcome, commit))
    }

    fn restore_key_packages(
        &self,
        held: &[(KeyPackageRef, KeyPackageBundle)],
    ) -> Result<(), Error> {
        for (hash_ref, bundle) in held {
            self.provider
                .storage()
                .write_key_package(hash_ref, bundle)
                .map_err(mls)?;
        }
        Ok(())
    }

    fn verify_key_package(
        &self,
        bytes: &[u8],
        profiles: &[VerifiedProfile],
    ) -> Result<KeyPackage, Error> {
        let package = KeyPackageIn::tls_deserialize_exact(bytes)
            .map_err(mls)?
            .validate(self.provider.crypto(), ProtocolVersion::Mls10)
            .map_err(mls)?;
        if package.ciphersuite() != CIPHERSUITE {
            return Err(Error::Ciphersuite);
        }
        // `validate` has checked that now lies inside the lifetime, so its length bounds it.
        let lifetime = package.life_time();
        if lifetime.not_after().saturating_sub(lifetime.not_before())
            > KEY_PACKAGE_LIFETIME_SECONDS + LIFETIME_MARGIN_SECONDS
        {
            return Err(Error::Lifetime);
        }
        verify_leaf(package.leaf_node(), profiles)?;
        Ok(package)
    }

    /// Joins the group a Welcome invites this device to. The Welcome must use [`CIPHERSUITE`],
    /// target a `KeyPackage` of this device that is still unused (or last-resort), and list only
    /// members [`verify_member`] accepts with `profiles`. On [`Error::UnknownOwner`] the `KeyPackage`
    /// is kept, so the Welcome joins once the owner's profile is given.
    ///
    /// # Errors
    /// Returns [`Error::Unexpected`] for a non-Welcome message, [`Error::Ciphersuite`]
    /// for an unsupported suite, or member-validation errors from [`verify_member`].
    /// Returns [`Error::Mls`] for decoding, staging, storage or group creation failures.
    pub fn join(&self, welcome: &[u8], profiles: &[VerifiedProfile]) -> Result<Group, Error> {
        let MlsMessageBodyIn::Welcome(welcome) = MlsMessageIn::tls_deserialize_exact(welcome)
            .map_err(mls)?
            .extract()
        else {
            return Err(Error::Unexpected);
        };
        if welcome.ciphersuite() != CIPHERSUITE {
            return Err(Error::Ciphersuite);
        }
        let config = MlsGroupJoinConfig::builder()
            .use_ratchet_tree_extension(true)
            .build();
        let storage = self.provider.storage();
        let held: Vec<(KeyPackageRef, KeyPackageBundle)> = welcome
            .secrets()
            .iter()
            .filter_map(|secret| {
                let hash_ref = secret.new_member();
                let bundle = storage.key_package(&hash_ref).ok().flatten()?;
                Some((hash_ref, bundle))
            })
            .collect();
        // Consumes the KeyPackage's private keys: a second Welcome for it finds none.
        let staged =
            StagedWelcome::new_from_welcome(&self.provider, &config, welcome, None).map_err(mls)?;
        for member in staged.members() {
            if let Err(error) = verify_member(&member.credential, &member.signature_key, profiles) {
                if matches!(error, Error::UnknownOwner(_)) {
                    self.restore_key_packages(&held)?;
                }
                return Err(error);
            }
        }
        Ok(Group {
            group: staged.into_group(&self.provider).map_err(mls)?,
        })
    }
}

/// What an incoming group message carried.
#[derive(PartialEq, Eq)]
pub enum Received {
    /// An application message and the Peer ID of the member who sent it.
    Message {
        /// Peer ID of the sender's identity.
        sender: String,
        /// The sending device's mailbox key, from its certificate.
        device: Vec<u8>,
        /// The decrypted bytes.
        plaintext: Vec<u8>,
    },
    /// A commit, checked and applied: the group is in its next epoch.
    Commit {
        /// Peer ID of the verified member who created the Commit.
        sender: String,
    },
}

/// Leaves out the text and the sender.
impl std::fmt::Debug for Received {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Message { .. } => f.debug_struct("Message").finish_non_exhaustive(),
            Self::Commit { .. } => f.write_str("Commit"),
        }
    }
}

/// One MLS group: a chat between the devices of its members.
pub struct Group {
    group: MlsGroup,
}

fn valid_metadata_extensions(
    current: &Extensions<GroupContext>,
    proposed: &Extensions<GroupContext>,
) -> bool {
    let mut metadata = false;
    for extension in proposed.iter() {
        match extension {
            Extension::Unknown(kind, data)
                if *kind == GROUP_METADATA_EXTENSION
                    && data.0.len() <= MAX_GROUP_METADATA_BYTES =>
            {
                metadata = true;
            }
            _ => {
                if !current.iter().any(|existing| existing == extension) {
                    return false;
                }
            }
        }
    }
    metadata
}

fn valid_metadata_change(
    epoch: u64,
    group_id: &[u8],
    current: &Extensions<GroupContext>,
    proposed: &Extensions<GroupContext>,
) -> bool {
    valid_metadata_extensions(current, proposed)
        && proposed
            .unknown(GROUP_METADATA_EXTENSION)
            .is_some_and(|extension| {
                GroupMetadata::decode(extension.0.as_slice()).is_ok_and(|metadata| {
                    metadata::validate_metadata(&metadata, epoch.saturating_add(1), group_id)
                        .is_ok()
                })
            })
}

fn check_commit_extensions(
    changes: bool,
    commit: &StagedCommit,
    epoch: u64,
    group_id: &[u8],
    current: &Extensions<GroupContext>,
) -> Result<(), Error> {
    if !changes {
        return Ok(());
    }
    let valid = commit
        .queued_proposals()
        .find_map(|proposal| match proposal.proposal() {
            Proposal::GroupContextExtensions(change) => Some(change.extensions()),
            _ => None,
        })
        .is_some_and(|extensions| valid_metadata_change(epoch, group_id, current, extensions));
    if valid {
        Ok(())
    } else {
        Err(Error::Credential)
    }
}

fn process_error<T: std::fmt::Display>(error: ProcessMessageError<T>) -> Error {
    if matches!(
        error,
        ProcessMessageError::ValidationError(ValidationError::UnableToDecrypt(
            MessageDecryptionError::SecretTreeError(SecretTreeError::TooDistantInThePast)
        ))
    ) {
        Error::TooDistant
    } else {
        mls(error)
    }
}

fn protocol_message(message: &[u8]) -> Result<ProtocolMessage, Error> {
    MlsMessageIn::tls_deserialize_exact(message)
        .map_err(mls)?
        .try_into_protocol_message()
        .map_err(|_| Error::Unexpected)
}

impl Group {
    /// The group `id` from `device`'s state, e.g. after [`Device::open`].
    ///
    /// # Errors
    /// Returns [`Error::Mls`] if reading the stored MLS group fails.
    pub fn load(device: &Device, id: &[u8]) -> Result<Option<Self>, Error> {
        let group = MlsGroup::load(device.provider.storage(), &GroupId::from_slice(id));
        Ok(group.map_err(mls)?.map(|group| Self { group }))
    }

    /// The group ID that names the chat to every member.
    #[must_use]
    pub fn id(&self) -> &[u8] {
        self.group.group_id().as_slice()
    }

    /// The current epoch: one more for every commit applied.
    #[must_use]
    pub fn epoch(&self) -> u64 {
        self.group.epoch().as_u64()
    }

    /// Peer IDs of all members' identities, one per device, in leaf order, revoked ones included.
    ///
    /// # Errors
    /// Returns [`Error::Credential`] if a member has an invalid certificate or key binding.
    pub fn members(&self) -> Result<Vec<String>, Error> {
        self.group
            .members()
            .map(|member| Ok(certified(&member.credential, &member.signature_key)?.0))
            .collect()
    }

    /// Device mailbox keys of every other member, from their certificates: where to deliver
    /// what this device sends to the group.
    ///
    /// # Errors
    /// Returns [`Error::Credential`] if another member's certificate or key binding is invalid.
    pub fn peer_device_keys(&self) -> Result<Vec<Vec<u8>>, Error> {
        let own = self.group.own_leaf_index();
        self.group
            .members()
            .filter(|member| member.index != own)
            .map(|member| {
                let (_, signed) = certified(&member.credential, &member.signature_key)?;
                device_key(&signed)
            })
            .collect()
    }

    /// Device mailbox keys `owner` lists that have no leaf here: own devices linked since the
    /// group began, which a member adds with [`Self::add`].
    ///
    /// # Errors
    /// Returns [`Error::Credential`] if a group or owner device certificate cannot be decoded or validated.
    pub fn missing_devices(&self, owner: &VerifiedProfile) -> Result<Vec<Vec<u8>>, Error> {
        let joined = self
            .group
            .members()
            .map(|member| device_key(&certified(&member.credential, &member.signature_key)?.1))
            .collect::<Result<Vec<_>, Error>>()?;
        Ok(owner
            .profile
            .devices
            .iter()
            .map(device_key)
            .collect::<Result<Vec<_>, Error>>()?
            .into_iter()
            .filter(|key| !joined.contains(key))
            .collect())
    }

    /// How many of `owner`'s devices with a leaf here sort before `device`: the devices that get
    /// to add a missing device first, so that two commits do not fork the group.
    ///
    /// # Errors
    /// Returns [`Error::Credential`] if this device or a group member has an invalid certificate.
    pub fn add_turn(&self, device: &Device, owner: &VerifiedProfile) -> Result<u64, Error> {
        let own = device.device_key()?;
        let mut turn = 0u64;
        for member in self.group.members() {
            let (peer_id, certificate) = certified(&member.credential, &member.signature_key)?;
            if peer_id == owner.peer_id && device_key(&certificate)? < own {
                turn = turn.saturating_add(1);
            }
        }
        Ok(turn)
    }

    /// How many members that stay sort before this device, or `None` if `profiles` drops no other
    /// member: the members that get to [`Self::remove_revoked`] first, so that two commits do not
    /// fork the group. A contact counts too, since a group of a contact and a lost device has no
    /// own device left.
    ///
    /// # Errors
    /// Returns [`Error::Credential`] if a required device certificate or member key binding is invalid.
    pub fn remove_turn(
        &self,
        device: &Device,
        profiles: &[VerifiedProfile],
    ) -> Result<Option<u64>, Error> {
        let own = device.device_key()?;
        let own_leaf = self.group.own_leaf_index();
        let (mut turn, mut revoked) = (0u64, false);
        for member in self.group.members() {
            if member.index == own_leaf {
                continue;
            }
            if dropped(&member.credential, &member.signature_key, profiles) {
                revoked = true;
            } else if device_key(&certified(&member.credential, &member.signature_key)?.1)? < own {
                turn = turn.saturating_add(1);
            }
        }
        Ok(revoked.then_some(turn))
    }

    /// Adds the devices of `packages`, each checked as in [`Device::create_group`]; returns the
    /// commit for the members and the Welcome for the new devices.
    ///
    /// # Errors
    /// Returns `KeyPackage` validation errors as in [`Device::create_group`], or
    /// [`Error::Mls`] for member addition, commit merge or serialization failures.
    pub fn add(
        &mut self,
        device: &Device,
        packages: &[Vec<u8>],
        profiles: &[VerifiedProfile],
    ) -> Result<(Vec<u8>, Vec<u8>), Error> {
        let packages = packages
            .iter()
            .map(|package| device.verify_key_package(package, profiles))
            .collect::<Result<Vec<_>, Error>>()?;
        let (commit, welcome, _) = self
            .group
            .add_members(&device.provider, &device.signer, &packages)
            .map_err(mls)?;
        self.group
            .merge_pending_commit(&device.provider)
            .map_err(mls)?;
        Ok((
            commit.to_bytes().map_err(mls)?,
            welcome.to_bytes().map_err(mls)?,
        ))
    }

    /// Remove every device of one identity and return the Commit for the remaining members.
    ///
    /// # Errors
    /// Returns [`Error::Credential`] for an absent or uncertified identity, or MLS removal errors.
    pub fn remove_member(
        &mut self,
        device: &Device,
        peer_id: &str,
        profiles: &[VerifiedProfile],
    ) -> Result<Vec<u8>, Error> {
        let mut removed = Vec::new();
        for member in self.group.members() {
            if verify_member(&member.credential, &member.signature_key, profiles)? == peer_id {
                removed.push(member.index);
            }
        }
        if removed.is_empty() {
            return Err(Error::Credential);
        }
        let (commit, _, _) = self
            .group
            .remove_members(&device.provider, &device.signer, &removed)
            .map_err(mls)?;
        self.group
            .merge_pending_commit(&device.provider)
            .map_err(mls)?;
        commit.to_bytes().map_err(mls)
    }

    /// Removes every other member whose owner's profile in `profiles` no longer lists it, leaving
    /// a member with no profile there; returns the commit to send to the group, or `None` if there
    /// is no such member.
    ///
    /// # Errors
    /// Returns [`Error::Mls`] if member removal, commit merge or serialization fails.
    pub fn remove_revoked(
        &mut self,
        device: &Device,
        profiles: &[VerifiedProfile],
    ) -> Result<Option<Vec<u8>>, Error> {
        let own = self.group.own_leaf_index();
        let revoked: Vec<_> = self
            .group
            .members()
            .filter(|member| {
                member.index != own && dropped(&member.credential, &member.signature_key, profiles)
            })
            .map(|member| member.index)
            .collect();
        if revoked.is_empty() {
            return Ok(None);
        }
        let (commit, _, _) = self
            .group
            .remove_members(&device.provider, &device.signer, &revoked)
            .map_err(mls)?;
        self.group
            .merge_pending_commit(&device.provider)
            .map_err(mls)?;
        Ok(Some(commit.to_bytes().map_err(mls)?))
    }

    /// Encrypts and signs `plaintext` for the current epoch; returns the MLS message bytes.
    ///
    /// # Errors
    /// Returns [`Error::Mls`] if creating or serializing the encrypted MLS message fails.
    pub fn encrypt(&mut self, device: &Device, plaintext: &[u8]) -> Result<Vec<u8>, Error> {
        self.group
            .create_message(&device.provider, &device.signer, plaintext)
            .map_err(mls)?
            .to_bytes()
            .map_err(mls)
    }

    /// Decrypts an application message or applies a commit; the sender and every new or updated
    /// leaf must pass [`verify_member`] with `profiles`. Group-metadata members also require an
    /// owner/admin role for Add/Remove and metadata changes, with role/ban changes owner-only.
    /// A refused commit, or one with unexpected extension changes, leaves the group as it was.
    ///
    /// # Errors
    /// Returns [`Error::Mls`] for decoding, message processing or commit merge failures;
    /// [`Error::Unexpected`] for unsupported message content or sender types; and
    /// credential/owner errors when member validation or extension policy rejects it.
    pub fn process(
        &mut self,
        device: &Device,
        message: &[u8],
        profiles: &[VerifiedProfile],
    ) -> Result<Received, Error> {
        let message = protocol_message(message)?;
        let processed = self
            .group
            .process_message(&device.provider, message)
            .map_err(process_error)?;
        let sender = processed.sender().clone();
        match processed.into_content() {
            ProcessedMessageContent::ApplicationMessage(message) => {
                let Sender::Member(index) = sender else {
                    return Err(Error::Unexpected);
                };
                let member = self.group.member_at(index).ok_or(Error::Credential)?;
                let sender = verify_member(&member.credential, &member.signature_key, profiles)?;
                let (_, signed) = certified(&member.credential, &member.signature_key)?;
                Ok(Received::Message {
                    sender,
                    device: device_key(&signed)?,
                    plaintext: message.into_bytes(),
                })
            }
            ProcessedMessageContent::StagedCommitMessage(commit) => {
                let changes_extensions = commit
                    .queued_proposals()
                    .any(|queued| matches!(queued.proposal(), Proposal::GroupContextExtensions(_)));
                let leaf = |leaf: &LeafNode| verify_leaf(leaf, profiles);
                let refused = commit
                    .add_proposals()
                    .map(|add| leaf(add.add_proposal().key_package().leaf_node()))
                    .chain(
                        commit
                            .update_proposals()
                            .map(|update| leaf(update.update_proposal().leaf_node())),
                    )
                    .chain(commit.update_path_leaf_node().map(leaf))
                    .find_map(Result::err);
                self.authorize_commit(&commit, &sender, changes_extensions, profiles)?;
                refused.map_or(Ok(()), Err)?;
                let sender = self.commit_sender(&sender, profiles)?;
                self.group
                    .merge_staged_commit(&device.provider, *commit)
                    .map_err(mls)?;
                Ok(Received::Commit { sender })
            }
            _ => Err(Error::Unexpected),
        }
    }

    /// The current group topic, derived from this epoch and bound to this group ID.
    ///
    /// # Errors
    /// Returns [`Error::Mls`] if the MLS exporter rejects the request.
    pub fn epoch_topic(&self, device: &Device) -> Result<Vec<u8>, Error> {
        self.export_secret(device, "dyapp/group-topic/v1", self.id(), 32)
    }

    /// Decode metadata only when it describes the current epoch; an older projection is expected
    /// between a membership Commit and its following metadata Commit.
    ///
    /// # Errors
    /// Returns [`Error::Metadata`] if the extension is malformed or bound to another group.
    pub fn metadata_if_current(&self) -> Result<Option<GroupMetadata>, Error> {
        let Some(extension) = self.group.extensions().unknown(GROUP_METADATA_EXTENSION) else {
            return Ok(None);
        };
        let metadata = GroupMetadata::decode(extension.0.as_slice())
            .map_err(|_| Error::Metadata("cannot decode"))?;
        if metadata.group_id != self.id() {
            return Err(Error::Metadata("group or epoch mismatch"));
        }
        if metadata.epoch != self.epoch() {
            return Ok(None);
        }
        metadata::validate_metadata(&metadata, self.epoch(), self.id())?;
        Ok(Some(metadata))
    }

    /// Decode and validate this epoch's group metadata.
    ///
    /// # Errors
    /// Returns [`Error::Metadata`] if the extension is absent, malformed or stale.
    pub fn metadata(&self) -> Result<GroupMetadata, Error> {
        self.metadata_if_current()?
            .ok_or(Error::Metadata("extension missing or stale"))
    }

    /// Replace group metadata in a new Commit and merge it locally.
    ///
    /// # Errors
    /// Returns [`Error::Metadata`] for invalid state or [`Error::Mls`] for Commit failures.
    pub fn set_metadata(
        &mut self,
        device: &Device,
        metadata: &GroupMetadata,
    ) -> Result<Vec<u8>, Error> {
        let next = self
            .epoch()
            .checked_add(1)
            .ok_or(Error::Metadata("epoch overflow"))?;
        let bytes = metadata::validate_metadata(metadata, next, self.id())?;
        let mut extensions = self.group.extensions().clone();
        extensions
            .add_or_replace(Extension::Unknown(
                GROUP_METADATA_EXTENSION,
                UnknownExtension(bytes),
            ))
            .map_err(mls)?;
        let (commit, _, _) = self
            .group
            .update_group_context_extensions(&device.provider, extensions, &device.signer)
            .map_err(mls)?;
        self.group
            .merge_pending_commit(&device.provider)
            .map_err(mls)?;
        commit.to_bytes().map_err(mls)
    }

    /// A secret of `length` bytes from the current epoch's exporter, as for per-call video keys;
    /// every member derives the same bytes for the same `label` and `context`.
    ///
    /// # Errors
    /// Returns [`Error::Mls`] if the MLS exporter rejects the request, including
    /// an unsupported output length or unavailable group state.
    pub fn export_secret(
        &self,
        device: &Device,
        label: &str,
        context: &[u8],
        length: usize,
    ) -> Result<Vec<u8>, Error> {
        self.group
            .export_secret(device.provider.crypto(), label, context, length)
            .map_err(mls)
    }
}

#[cfg(test)]
mod tests;
