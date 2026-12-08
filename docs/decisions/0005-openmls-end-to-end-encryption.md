# 0005. End-to-end encryption with MLS (openmls)

- **Status:** Accepted
- **Date:** 2026-12-08

## Context

Private data ([ADR 0003](0003-public-signed-profile-encrypted-private-data.md)) needs end-to-end
encryption with forward secrecy and post-compromise security. A key schedule written by us is where
cryptographic bugs come from. `rust/messaging` declares `chacha20poly1305` and encrypts nothing.

**openmls** implements MLS ([RFC 9420](https://www.rfc-editor.org/rfc/rfc9420)) under the MIT
licence. SRLabs audited it in 2025–2026; the one high-severity finding was fixed in 0.8.1 and 0.7.3
([report](https://blog.openmls.tech/SRL-OpenMLS_security_assurance_assessment.pdf),
[summary](https://blog.phnx.im/openmls-independent-security-audit/)).

## Decision

Encrypt everything private with **MLS via the `openmls` crate**:

- Use stable OpenMLS 0.9 and pin `sew-mls-crypto` 0.11.7 for the crypto provider and
  device signature key pairs. The provider uses RustCrypto and the `hpke` crate.
  This removes the old helpers' dependency on vulnerable `crypto-bigint` 0.5.5.
- Each conversation is an MLS group; a one-to-one chat is a group of the two users' devices.
- Ciphersuite `MLS_128_DHKEMX25519_AES128GCM_SHA256_Ed25519` (0x0001, mandatory to implement).
  It is the only suite accepted: a KeyPackage or Welcome with another is rejected, and nothing is
  negotiated. A new suite comes with a dated cut-over.
- **Credentials.** Every device has its own MLS signature key (RFC 9420 requires unique keys per
  member), certified by the user's Ed25519 identity key. A client accepts a member only if the
  certificate chains to the Peer ID ([ADR 0004](0004-identity-keys.md)).
- **KeyPackages:** each device publishes a few single-use KeyPackages plus a last-resort one to the
  bootstrap network ([ADR 0007](0007-open-bootstrap-network.md)); a first message starts the group
  from one of them.
- **Attachments** are not MLS messages: each blob is encrypted under its own random key with
  AES-256-GCM (`aes-gcm` 0.10), and the key and
  hashes travel inside an MLS message.
- **Video** takes its per-call frame key from the MLS exporter of the chat's group
  ([ADR 0013](0013-video-calls-one-to-one.md)): SFrame (RFC 9605) with cipher suite
  `AES_128_GCM_SHA256_128`, the same AES-128-GCM and SHA-256 as MLS suite 0x0001, through
  `aes-gcm` 0.10, `hkdf` 0.13 and `sha2` 0.11.

## Consequences

- MLS commits are ordered per group: two devices committing at once need a retry, and offline
  delivery ([ADR 0009](0009-message-delivery-and-storage.md)) must carry commits as well as
  messages.
- Consumed KeyPackages must be replenished; an exhausted device falls back to its last-resort
  KeyPackage, which weakens forward secrecy for that first message.
- 0x0001 is not post-quantum: ciphertext recorded today can be read once X25519 falls. A hybrid
  post-quantum suite is planned once openmls ships an audited one.
- Implemented in `rust/messaging/src/mls.rs`: credentials, the suite and KeyPackage checks,
  groups, messages, commits, the exporter and the sealed state (`Device::seal`/`open`). Not
  implemented: the client that stores that state and sends through mailboxes.
