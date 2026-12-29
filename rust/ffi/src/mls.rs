//! MLS end-to-end encryption over FFI: thin wrappers around `dyapp_messaging::mls`.
//!
//! Profiles cross as encoded `SignedRecord`s: the newest profile the app holds for every member's
//! owner. The app stores the wrapped state key once and a fresh [`MlsDevice::seal`] after every
//! call that changes state, before sending what that call returned.

use crate::{CoreError, IdentityKey, KeyStore};
use dyapp_identity::SignedRecord;
use dyapp_messaging::mls::{self, Device, Group, Received};
use dyapp_profile::VerifiedProfile;
use prost::Message as _;
use std::sync::{Arc, Mutex};
use zeroize::Zeroizing;

impl From<mls::Error> for CoreError {
    fn from(error: mls::Error) -> Self {
        Self::Failed(error.to_string())
    }
}

pub(crate) fn verified(profiles: &[Vec<u8>]) -> Result<Vec<VerifiedProfile>, CoreError> {
    profiles
        .iter()
        .map(|bytes| {
            let record = SignedRecord::decode(bytes.as_slice())
                .map_err(|e| CoreError::Failed(e.to_string()))?;
            dyapp_profile::verify(&record).map_err(|e| CoreError::Failed(e.to_string()))
        })
        .collect()
}

/// The state key `store` unwraps from `wrapped`.
pub(crate) fn unwrap_state_key(
    store: &Arc<dyn KeyStore>,
    wrapped: Vec<u8>,
) -> Result<Zeroizing<[u8; 32]>, CoreError> {
    let key = Zeroizing::new(store.unwrap(wrapped)?);
    let key: [u8; 32] = key
        .as_slice()
        .try_into()
        .map_err(|_| CoreError::Failed("unwrapped key is not 32 bytes".to_string()))?;
    Ok(Zeroizing::new(key))
}

fn poisoned<T>(_: T) -> CoreError {
    CoreError::Failed("MLS group lock poisoned".to_string())
}

/// One device's MLS keys and groups, with the random key that seals them.
#[derive(uniffi::Object)]
pub struct MlsDevice {
    device: Device,
    state_key: Zeroizing<[u8; 32]>,
}

#[uniffi::export]
impl MlsDevice {
    /// A device with a new MLS key, certified by `identity` with the device key `device_key`
    /// at `generation`, and a new state key.
    #[uniffi::constructor]
    ///
    /// # Errors
    ///
    /// Returns an error if device certification, MLS initialization or state-key generation fails.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn new(
        identity: Arc<IdentityKey>,
        device_key: Arc<IdentityKey>,
        generation: u64,
    ) -> Result<Arc<Self>, CoreError> {
        Ok(Arc::new(Self {
            device: Device::new(
                &identity.identity,
                device_key.identity.public_key(),
                generation,
            )?,
            state_key: Zeroizing::new(Device::state_key()?),
        }))
    }

    /// The device that [`MlsDevice::seal`] wrote to `sealed`, under the state key `store`
    /// unwraps from `wrapped_key`.
    #[uniffi::constructor]
    ///
    /// # Errors
    ///
    /// Returns an error if keystore unwrapping fails, the key has the wrong length, or the sealed
    /// state cannot be authenticated or restored.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn open(
        store: Arc<dyn KeyStore>,
        wrapped_key: Vec<u8>,
        sealed: Vec<u8>,
    ) -> Result<Arc<Self>, CoreError> {
        let state_key = unwrap_state_key(&store, wrapped_key)?;
        Ok(Arc::new(Self {
            device: Device::open(&sealed, &state_key)?,
            state_key,
        }))
    }

    /// The state key encrypted by `store`, for the app to persist once.
    ///
    /// # Errors
    ///
    /// Returns an error if the platform keystore cannot wrap the state key.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn wrap_state_key(&self, store: Arc<dyn KeyStore>) -> Result<Vec<u8>, CoreError> {
        // shortcut: owned FFI/managed buffers are freed, not guaranteed wiped;
        // revisit the callback contract if borrowed wipeable buffers become supported.
        Ok(store.wrap(self.state_key.to_vec())?)
    }

    /// All MLS state encrypted under the state key.
    ///
    /// # Errors
    ///
    /// Returns an error if device-state serialization or authenticated encryption fails.
    pub fn seal(&self) -> Result<Vec<u8>, CoreError> {
        Ok(self.device.seal(&self.state_key)?)
    }

    /// The encoded signed certificate for the owner's profile device list.
    pub fn certificate(&self) -> Vec<u8> {
        self.device.certificate().encode_to_vec()
    }

    /// A `KeyPackage` to publish; a single-use one serves one Welcome.
    ///
    /// # Errors
    ///
    /// Returns an error if MLS key-package generation or state persistence fails.
    pub fn key_package(&self, last_resort: bool) -> Result<Vec<u8>, CoreError> {
        Ok(self.device.key_package(last_resort)?)
    }

    /// A new group with the devices behind `key_packages`, and the Welcome to send them.
    ///
    /// # Errors
    ///
    /// Returns an error if a supplied profile is malformed or fails verification, or if member
    /// validation, MLS group creation or Welcome serialization fails.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn create_group(
        &self,
        key_packages: Vec<Vec<u8>>,
        profiles: Vec<Vec<u8>>,
    ) -> Result<MlsNewGroup, CoreError> {
        let (group, welcome) = self
            .device
            .create_group(&key_packages, &verified(&profiles)?)?;
        Ok(MlsNewGroup {
            group: Arc::new(MlsGroup {
                group: Mutex::new(group),
            }),
            welcome,
        })
    }

    /// Joins the group that `welcome` invites this device to.
    ///
    /// # Errors
    ///
    /// Returns an error if a supplied profile is malformed or fails verification, or if Welcome
    /// validation, device membership checks or MLS state persistence fails.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn join(
        &self,
        welcome: Vec<u8>,
        profiles: Vec<Vec<u8>>,
    ) -> Result<Arc<MlsGroup>, CoreError> {
        let group = self.device.join(&welcome, &verified(&profiles)?)?;
        Ok(Arc::new(MlsGroup {
            group: Mutex::new(group),
        }))
    }

    /// The group with `id` from this device's state, if any.
    ///
    /// # Errors
    ///
    /// Returns an error if stored MLS group state cannot be loaded; an absent group returns `None`.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn load_group(&self, id: Vec<u8>) -> Result<Option<Arc<MlsGroup>>, CoreError> {
        Ok(Group::load(&self.device, &id)?.map(|group| {
            Arc::new(MlsGroup {
                group: Mutex::new(group),
            })
        }))
    }
}

/// A group [`MlsDevice::create_group`] started and its Welcome.
#[derive(uniffi::Record)]
pub struct MlsNewGroup {
    /// The new group.
    pub group: Arc<MlsGroup>,
    /// The Welcome to send to the added devices.
    pub welcome: Vec<u8>,
}

/// A membership addition's personal-mailbox values.
#[derive(uniffi::Record)]
pub struct MlsAdd {
    /// Commit for the current members.
    pub commit: Vec<u8>,
    /// Welcome for the added devices.
    pub welcome: Vec<u8>,
}

/// What an incoming group message carried.
#[derive(PartialEq, Eq, uniffi::Enum)]
pub enum MlsReceived {
    /// An application message from the member with `sender` as Peer ID.
    Message {
        /// Hex Peer ID of the sender's owner.
        sender: String,
        /// The decrypted bytes.
        plaintext: Vec<u8>,
    },
    /// A commit, now applied.
    Commit,
}

/// Leaves out the text and the sender.
impl std::fmt::Debug for MlsReceived {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Message { .. } => f.debug_struct("Message").finish_non_exhaustive(),
            Self::Commit => f.write_str("Commit"),
        }
    }
}

/// One MLS group of an [`MlsDevice`]; every call takes that device.
#[derive(uniffi::Object)]
pub struct MlsGroup {
    group: Mutex<Group>,
}

#[uniffi::export]
impl MlsGroup {
    /// The group ID, for [`MlsDevice::load_group`].
    ///
    /// # Errors
    ///
    /// Returns an error if the group lock is poisoned.
    pub fn id(&self) -> Result<Vec<u8>, CoreError> {
        Ok(self.group.lock().map_err(poisoned)?.id().to_vec())
    }

    /// The current epoch: one more for every commit applied.
    ///
    /// # Errors
    /// Returns an error if the group lock is poisoned.
    pub fn epoch(&self) -> Result<u64, CoreError> {
        Ok(self.group.lock().map_err(poisoned)?.epoch())
    }

    /// The current 32-byte group topic, derived from this epoch and bound to the group ID.
    ///
    /// # Errors
    /// Returns an error if the group lock is poisoned or the MLS exporter rejects the request.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn epoch_topic(&self, device: Arc<MlsDevice>) -> Result<Vec<u8>, CoreError> {
        Ok(self
            .group
            .lock()
            .map_err(poisoned)?
            .epoch_topic(&device.device)?)
    }

    /// Hex Peer IDs of the members' owners.
    ///
    /// # Errors
    ///
    /// Returns an error if the group lock is poisoned or member credentials cannot be decoded.
    pub fn members(&self) -> Result<Vec<String>, CoreError> {
        Ok(self.group.lock().map_err(poisoned)?.members()?)
    }

    /// An application message for the group.
    ///
    /// # Errors
    ///
    /// Returns an error if the group lock is poisoned or MLS message encryption or persistence fails.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn encrypt(
        &self,
        device: Arc<MlsDevice>,
        plaintext: Vec<u8>,
    ) -> Result<Vec<u8>, CoreError> {
        Ok(self
            .group
            .lock()
            .map_err(poisoned)?
            .encrypt(&device.device, &plaintext)?)
    }

    /// Decrypts a message or applies a commit from the group.
    ///
    /// # Errors
    ///
    /// Returns an error if the group lock is poisoned, a profile is invalid, or message parsing,
    /// authentication, sender authorization or MLS state processing fails.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn process(
        &self,
        device: Arc<MlsDevice>,
        message: Vec<u8>,
        profiles: Vec<Vec<u8>>,
    ) -> Result<MlsReceived, CoreError> {
        let received = self.group.lock().map_err(poisoned)?.process(
            &device.device,
            &message,
            &verified(&profiles)?,
        )?;
        Ok(match received {
            Received::Message {
                sender, plaintext, ..
            } => MlsReceived::Message { sender, plaintext },
            Received::Commit { .. } => MlsReceived::Commit,
        })
    }

    /// Adds devices and returns the `Commit` for current members and `Welcome` for the new devices.
    /// Both values belong in personal device mailboxes, not the group topic.
    ///
    /// # Errors
    /// Returns an error if the group lock is poisoned, a profile or `KeyPackage` is invalid,
    /// or member addition, commit generation or MLS persistence fails.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn add(
        &self,
        device: Arc<MlsDevice>,
        key_packages: Vec<Vec<u8>>,
        profiles: Vec<Vec<u8>>,
    ) -> Result<MlsAdd, CoreError> {
        let (commit, welcome) = self.group.lock().map_err(poisoned)?.add(
            &device.device,
            &key_packages,
            &verified(&profiles)?,
        )?;
        Ok(MlsAdd { commit, welcome })
    }

    /// The commit removing members their owner's profile no longer lists, if any.
    ///
    /// # Errors
    ///
    /// Returns an error if the group lock is poisoned, a supplied profile is invalid, or revoked
    /// member removal, commit generation or MLS state persistence fails.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn remove_revoked(
        &self,
        device: Arc<MlsDevice>,
        profiles: Vec<Vec<u8>>,
    ) -> Result<Option<Vec<u8>>, CoreError> {
        Ok(self
            .group
            .lock()
            .map_err(poisoned)?
            .remove_revoked(&device.device, &verified(&profiles)?)?)
    }

    /// `length` bytes from the epoch's exporter for `label` and `context`.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested length cannot fit the platform, the group lock is poisoned,
    /// or the MLS exporter rejects the request.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn export_secret(
        &self,
        device: Arc<MlsDevice>,
        label: String,
        context: Vec<u8>,
        length: u32,
    ) -> Result<Vec<u8>, CoreError> {
        let length = usize::try_from(length).map_err(|e| CoreError::Failed(e.to_string()))?;
        Ok(self.group.lock().map_err(poisoned)?.export_secret(
            &device.device,
            &label,
            &context,
            length,
        )?)
    }
}

#[cfg(test)]
mod tests;
