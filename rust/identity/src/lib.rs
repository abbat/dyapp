//! Long-lived Ed25519 identity key and signed records.
//!
//! The Peer ID is the hex SHA-256 of the identity public key. A record is signed over a domain
//! label and the exact payload bytes that travel on the wire, so a signature for one record kind
//! cannot be replayed as another and no re-encoding is needed before verification.

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

mod hex;
pub use hex::encode as hex;

pub mod network;
pub mod profile_link;
pub mod safety;

/// Why a signed record or key was rejected.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    /// The public key is not a valid 32-byte Ed25519 key.
    #[error("invalid public key")]
    InvalidKey,
    /// The signature is malformed or does not match the key, domain and payload.
    #[error("invalid signature")]
    InvalidSignature,
}

// One registry generates variants, labels and the complete test set together.
macro_rules! signature_domains {
    ($($(#[$doc:meta])* $variant:ident => $label:literal),+ $(,)?) => {
        /// What a signature covers; each kind of signed data has its own label.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Domain {
            $($(#[$doc])* $variant),+
        }

        impl Domain {
            fn label(self) -> &'static [u8] {
                match self {
                    $(Self::$variant => $label),+
                }
            }

            #[cfg(test)]
            const ALL: &'static [Self] = &[$(Self::$variant),+];
        }
    };
}

signature_domains! {
    /// A public profile, signed by the owner's identity key.
    Profile => b"dyapp/profile/v1\0",
    /// A profile with an owner-signed previous-state fence.
    ProfileConditional => b"dyapp/profile-conditional/v1\0",
    /// A search-only withdrawal, never account deletion authority.
    SearchWithdrawal => b"dyapp/search-withdrawal/v1\0",
    /// One device's mailbox and MLS keys, certified by the owner.
    DeviceCertificate => b"dyapp/device-certificate/v1\0",
    /// The identity key a device accepts as its owner (the payload), signed by its device key.
    DeviceOwner => b"dyapp/device-owner/v1\0",
    /// A device's published MLS `KeyPackage`.
    KeyPackage => b"dyapp/keypackage/v1\0",
    /// A mailbox envelope, signed by the sender's device key.
    Envelope => b"dyapp/envelope/v1\0",
    /// A mailbox fetch, signed by the mailbox's device key.
    MailboxFetch => b"dyapp/mailbox-fetch/v1\0",
    /// A mailbox ack, signed by the mailbox's device key.
    MailboxAck => b"dyapp/mailbox-ack/v1\0",
    /// A contact's permission to write to a mailbox for one day, signed by its device key.
    WriteToken => b"dyapp/write-token/v1\0",
    /// Write token keys a mailbox no longer accepts, signed by its device key.
    MailboxRevoke => b"dyapp/mailbox-revoke/v1\0",
    /// The list of an owner's media blobs, signed by the owner's identity key.
    MediaKeep => b"dyapp/media-keep/v1\0",
    /// Conditional media ownership and authenticated state queries, signed by the owner.
    MediaConditionalKeep => b"dyapp/media-conditional-keep/v1\0",
    /// Chat attachment blobs, signed by the sender's identity key.
    MediaAttach => b"dyapp/media-attach/v1\0",
    /// A liveness signal that keeps the owner's profile stored, signed by the identity key.
    Heartbeat => b"dyapp/heartbeat/v1\0",
    /// An operator's deny list, signed by the node's libp2p key.
    DenyList => b"dyapp/deny-list/v1\0",
}

mod generated {
    // prost emits no docs for messages without proto comments.
    #![expect(missing_docs, reason = "prost-generated messages omit documentation")]
    include!(concat!(env!("OUT_DIR"), "/dyapp.identity.rs"));
}
pub use generated::SignedRecord;

impl SignedRecord {
    /// Checks the signature and returns the signer's Peer ID.
    ///
    /// # Errors
    /// Returns [`Error::InvalidKey`] for an invalid Ed25519 public key, or
    /// [`Error::InvalidSignature`] for a malformed signature or one that does not
    /// authenticate this payload in `domain`.
    pub fn verify(&self, domain: Domain) -> Result<String, Error> {
        let key: [u8; 32] = self
            .public_key
            .as_slice()
            .try_into()
            .map_err(|_| Error::InvalidKey)?;
        let key = VerifyingKey::from_bytes(&key).map_err(|_| Error::InvalidKey)?;
        let signature =
            Signature::from_slice(&self.signature).map_err(|_| Error::InvalidSignature)?;
        key.verify_strict(&signed_bytes(domain, &self.payload), &signature)
            .map_err(|_| Error::InvalidSignature)?;
        Ok(peer_id(key.as_bytes()))
    }
}

/// Hex SHA-256 of an identity public key.
#[must_use]
pub fn peer_id(public_key: &[u8; 32]) -> String {
    hex(&key_hash(public_key))
}

/// SHA-256 of a public key: the raw peer ID of an identity, the mailbox address of a device.
#[must_use]
pub fn key_hash(public_key: &[u8; 32]) -> [u8; 32] {
    sha256(public_key)
}

/// SHA-256 of `data`.
#[must_use]
pub fn sha256(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

/// HMAC-SHA256 (RFC 2104) for domain-separated capability proofs.
#[must_use]
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut normalized = [0u8; 64];
    if key.len() > normalized.len() {
        for (slot, value) in normalized.iter_mut().zip(sha256(key)) {
            *slot = value;
        }
    } else {
        for (slot, value) in normalized.iter_mut().zip(key) {
            *slot = *value;
        }
    }
    let mut inner = [0x36u8; 64];
    let mut outer = [0x5cu8; 64];
    for ((inner, outer), key) in inner.iter_mut().zip(outer.iter_mut()).zip(normalized) {
        *inner ^= key;
        *outer ^= key;
    }
    let inner_hash = sha256(&[inner.as_slice(), data].concat());
    sha256(&[outer.as_slice(), inner_hash.as_slice()].concat())
}

fn signed_bytes(domain: Domain, payload: &[u8]) -> Vec<u8> {
    [domain.label(), payload].concat()
}

/// An Ed25519 signing key: the user's identity key, which signs profiles (and later device
/// certificates) and nothing else, or a device key, which signs mailbox requests.
pub struct Identity {
    key: SigningKey,
}

/// Shows the peer ID only, never the secret key.
impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Identity").field(&self.peer_id()).finish()
    }
}

impl Identity {
    /// A new key from the OS random number generator.
    ///
    /// # Errors
    ///
    /// Returns an error if the OS random number generator cannot fill the secret key bytes.
    pub fn try_generate() -> Result<Self, getrandom::Error> {
        let mut secret = Zeroizing::new([0u8; 32]);
        // Like OsRng before it: no key without the OS random number generator.
        getrandom::fill(&mut secret[..])?;
        Ok(Self::from_secret(&secret))
    }

    /// The key whose Ed25519 secret is `secret`.
    #[must_use]
    pub fn from_secret(secret: &[u8; 32]) -> Self {
        Self {
            key: SigningKey::from_bytes(secret),
        }
    }

    /// Owned secret bytes, cleared when this guard is dropped.
    #[must_use]
    pub fn secret(&self) -> Zeroizing<[u8; 32]> {
        let mut secret = Zeroizing::new([0u8; 32]);
        secret.copy_from_slice(self.key.as_bytes());
        secret
    }

    /// The Ed25519 public key bytes.
    #[must_use]
    pub fn public_key(&self) -> [u8; 32] {
        self.key.verifying_key().to_bytes()
    }

    /// Hex SHA-256 of the public key: see [`peer_id`].
    #[must_use]
    pub fn peer_id(&self) -> String {
        peer_id(&self.public_key())
    }

    /// Signs `payload` in `domain` and returns it with the public key and signature.
    #[must_use]
    pub fn sign(&self, domain: Domain, payload: Vec<u8>) -> SignedRecord {
        let signature = self.key.sign(&signed_bytes(domain, &payload));
        SignedRecord {
            public_key: self.public_key().to_vec(),
            payload,
            signature: signature.to_bytes().to_vec(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_domain_has_a_unique_prefix_free_label_separate_from_libp2p() {
        // Verified against the locked primary crate sources:
        // libp2p-core 0.44.0 peer_record.rs (legacy and standard domains);
        // libp2p-noise 0.47.0 protocol.rs, libp2p-tls 0.7.0 certificate.rs,
        // libp2p-gossipsub 0.50.0 protocol.rs. Recheck when these dependencies change.
        let libp2p_labels: &[&[u8]] = &[
            b"libp2p-routing-state",
            b"libp2p-peer-record",
            b"noise-libp2p-static-key:",
            b"libp2p-tls-handshake:",
            b"libp2p-pubsub:",
        ];
        for domain in Domain::ALL {
            let label = domain.label();
            assert!(label.starts_with(b"dyapp/"), "{domain:?}");
            assert_eq!(label.last(), Some(&0), "{domain:?}");
            assert!(!label[..label.len() - 1].contains(&0), "{domain:?}");
            for other in Domain::ALL.iter().filter(|other| *other != domain) {
                assert!(!label.starts_with(other.label()), "{domain:?} vs {other:?}");
            }
            for external in libp2p_labels {
                assert!(
                    !label.starts_with(external) && !external.starts_with(label),
                    "{domain:?} overlaps libp2p label"
                );
            }
        }
    }

    #[test]
    fn signatures_verify_only_in_their_own_domain() {
        let identity = Identity::try_generate().unwrap();
        for domain in Domain::ALL {
            let record = identity.sign(*domain, b"same payload".to_vec());
            for other in Domain::ALL {
                let result = record.verify(*other);
                if domain == other {
                    assert_eq!(result, Ok(identity.peer_id()), "{domain:?}");
                } else {
                    assert_eq!(
                        result,
                        Err(Error::InvalidSignature),
                        "{domain:?} vs {other:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn sign_verify_and_tamper() {
        let identity = Identity::try_generate().unwrap();
        let record = identity.sign(Domain::Profile, b"hello".to_vec());
        assert_eq!(record.verify(Domain::Profile), Ok(identity.peer_id()));
        assert_eq!(identity.peer_id().len(), 64);

        let mut tampered = record.clone();
        tampered.payload[0] ^= 1;
        assert_eq!(
            tampered.verify(Domain::Profile),
            Err(Error::InvalidSignature)
        );

        let mut other_key = record.clone();
        other_key.public_key = Identity::try_generate().unwrap().public_key().to_vec();
        assert_eq!(
            other_key.verify(Domain::Profile),
            Err(Error::InvalidSignature)
        );

        let mut short = record;
        short.public_key.pop();
        assert_eq!(short.verify(Domain::Profile), Err(Error::InvalidKey));
    }

    #[test]
    fn debug_shows_the_peer_id_and_not_the_secret() {
        let identity = Identity::from_secret(&[0xab; 32]);
        let debug = format!("{identity:?}");
        assert_eq!(debug, format!("Identity({:?})", identity.peer_id()));
        let secret: String = hex(&identity.secret()[..]);
        assert!(!debug.contains(&secret) && !debug.contains("171"));
    }

    #[test]
    fn hmac_sha256_matches_the_rfc_vector() {
        assert_eq!(
            hex(&hmac_sha256(
                b"key",
                b"The quick brown fox jumps over the lazy dog"
            )),
            "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8"
        );
    }

    #[test]
    fn key_hash_is_sha256_of_the_key() {
        // SHA-256 of 32 zero bytes.
        let zero = "66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925";
        assert_eq!(peer_id(&[0; 32]), zero);
        assert_ne!(key_hash(&[1; 32]), key_hash(&[0; 32]));
    }

    #[test]
    fn secret_round_trip_keeps_peer_id() {
        let identity = Identity::try_generate().unwrap();
        let secret: Zeroizing<[u8; 32]> = identity.secret();
        assert_eq!(Identity::from_secret(&secret).peer_id(), identity.peer_id());
    }
}
