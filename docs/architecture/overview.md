# Architecture Overview

This page separates **what exists in the repository today** from the **target
design**. A *library prototype* compiles and has unit tests. A *stub* exposes
interfaces around unfinished core logic. A *skeleton* provides project scaffolding.
A *planned* component still needs implementation. For downloads and setup, see the
[README](../../README.md).

For what each party can observe, see [Privacy and Metadata Visibility](../security/privacy.md).

## Application screenshots

| English | Russian |
| --- | --- |
| ![Search for people on desktop and Android](https://github.com/abbat/dyapp/releases/download/v0.0.2/dyapp-readme-search-en.webp) | ![Search for people with Russian localization](https://github.com/abbat/dyapp/releases/download/v0.0.2/dyapp-readme-search-ru.webp) |
| ![Encrypted chat on desktop and Android](https://github.com/abbat/dyapp/releases/download/v0.0.2/dyapp-readme-chat-en.webp) | ![Encrypted chat with Russian localization](https://github.com/abbat/dyapp/releases/download/v0.0.2/dyapp-readme-chat-ru.webp) |

## Actual architecture (today)

```text
 Native platform apps (UniFFI or direct Rust calls into the shared client core)
 ┌──────────────┬───────────────┬──────────────┬──────────────────────────┐
 │ clients/android/     │ clients/ios/, clients/macos/  │ clients/desktop/     │ clients/linux/, clients/windows/          │
 │ Kotlin       │ Swift         │ Tauri shell  │ Tauri apps (excluded from │
 │ RustBridge.kt│ RustBridge    │              │ the Cargo workspace)      │
 │ (UniFFI,     │ .swift (UniFFI│              │                           │
 │  Kotlin)     │  Swift)       │              │                           │
 └──────┬───────┴───────────────┴──────────────┴──────────────────────────┘
        │  UniFFI (Android, iOS, macOS)
        ▼
 rust/ffi  (uniffi, dyapp.udl)
   ├──► rust/profile    (signed profile) ──► rust/identity (Ed25519)
   ├──► rust/messaging  (ChaCha20-Poly1305)
   ├──► rust/p2p-net    (libp2p node; not called by ffi yet)
   └──► rust/video      (webrtc) ──► rust/messaging

 rust/bootstrap  (dyappd: libp2p node protocol + SQLite, separate server process)
   └──► identity, profile, p2p-net   (Cargo dependencies; tests also use messaging, video)
```

Apps and `dyappd` talk over the network today. Native clients use the served node protocols through
the shared Rust client for profiles, search, mailbox delivery, pair/group chats and reactions. There
is no WebRTC signaling channel.

| Component | Source | Status | What it really does |
|-----------|--------|--------|---------------------|
| Identity | `rust/identity/src/` | library | Ed25519 identity key, `SignedRecord` (protobuf) signed over a domain label, peer ID = hex SHA-256 of the public key; the key is not persisted or exposed over FFI yet |
| Profile | `rust/profile/src/` | library | Public `Profile` (protobuf), signature and content checks, highest version wins, tombstone for deletion |
| Messaging | `rust/messaging/src/` | library prototype | Message types, hybrid logical clock, in-memory queue, MLS groups in `mls.rs` (openmls, in-memory state) |
| P2P networking | `rust/p2p-net/src/` | library | libp2p 0.57 swarm: QUIC and TCP+Noise+Yamux, Kademlia `/dyapp/kad`, identify, AutoNAT; request-response `/dyapp/node`, `/dyapp/profile` with `ProtoCodec` ([P2P networking](p2p-networking.md)) |
| Video | `rust/video/src/` | library prototype | `session.rs` creates a real WebRTC offer or answer and applies the remote description and candidates; no media; no frame encryption |
| FFI | `rust/ffi/src/lib.rs`, `dyapp.udl` | native boundary | UniFFI surface over the crates above |
| Bootstrap server | `rust/bootstrap/src/service.rs`, `storage.rs` | library prototype | Answers every served protocol ([bootstrap](bootstrap.md#served-protocol)), SQLite storage, rate limiter (`rate_limit.rs`), Reed-Solomon media (`replication.rs`); profiles must be signed by their owner, mailbox reads by the device; mailbox push, replication to five DHT points and repair |
| Node | `rust/bootstrap/src/bin/dyappd/main.rs`, `node.rs`, `node/open.rs`, `config.rs` | prototype | TOML/env config, startup checks, node key; `node::open` starts the libp2p node for `dyappd` and the Linux desktop app ([embedded node](../design/desktop-runtime-lifecycle.md#why-the-desktop-node-runs-in-the-app)) and serves the node protocol ([bootstrap](bootstrap.md#served-protocol)) |
| Node client | `rust/bootstrap/src/bin/dyappd/client.rs` | prototype | `dyappd info` and the other libp2p client commands for the node protocol; used by network tests |
| Android app | `clients/android/` | native client | Kotlin/Compose client with Android Keystore-backed identity storage, profiles, search, pair/group chats and reactions |
| iOS app | `clients/ios/` | native client | SwiftUI and UniFFI Swift bindings with Keychain-backed identity storage |
| Desktop | `clients/desktop/main.rs` | native client | Tauri shell with credential-backed identities, profiles, search, pair/group chats and reactions |
| Linux / Windows / macOS | `clients/linux/`, `clients/windows/`, `clients/macos/` | desktop clients | Thin Tauri crates over shared desktop source, outside the root Cargo workspace |
| Protobuf schemas | `proto/` | partial | `build.rs` in `identity`, `profile` and `p2p-net` generates `prost` types with protox (no `protoc`); `node.proto` defines every served node protocol; no gRPC/tonic |

Distinctions that matter when reading the other docs:

- **Node vs network.** `dyappd` nodes find each other over Kademlia from the operator's
  `seeds`, replicate profiles, envelopes and media to their DHT holders and repair them; each
  keeps its own SQLite stores. Apps use the same node protocols through the shared Rust client.
- **WebRTC media vs QUIC messaging.** Video uses the `webrtc` crate (its own
  ICE/DTLS/SRTP stack); messaging is meant to run over libp2p. They are
  separate transports and share no connection.

## Target architecture (planned)

Everything in this section is design intent, not code.

```text
 Native mobile apps (Kotlin, Swift) and Tauri desktop (Linux, Windows, macOS)
        │  UniFFI (mobile); direct crate calls (Tauri)
        ▼
 Rust core: identity · profile · messaging · p2p-net · video
        │                         │
        │ libp2p (QUIC, TCP)      │ WebRTC media (peer-to-peer)
        ▼                         ▼
   other peers  ◄──── signaling channel (planned, undecided)
        │
        │ libp2p node protocol (mailbox, profiles, search)
        ▼
 bootstrap nodes (dyappd + SQLite)
```

Decided (see the [ADRs](../decisions/README.md)):

- **Network stack: rust-libp2p** (Kademlia DHT, QUIC, Noise, NAT traversal)
  with subnet limits, node-ID proof-of-work and disjoint lookups against Sybil
  and eclipse attacks
  ([ADR 0008](../decisions/0008-sybil-and-eclipse-defences.md)). The current node has none
  of these defences.
- **Rust core, native apps on mobile, one Tauri desktop client on Linux, Windows and macOS**
  ([ADR 0002](../decisions/0002-rust-core-native-apps-tauri-desktop.md)).
- **Public signed profile, end-to-end encrypted private data**
  ([ADR 0003](../decisions/0003-public-signed-profile-encrypted-private-data.md)).
- **Open bootstrap network:** anyone may run a node, a DHT is expected for
  discovery, TURN only from network nodes (no commercial relays)
  ([ADR 0007](../decisions/0007-open-bootstrap-network.md)).
- **Identity:** Peer ID = hash of a long-lived Ed25519 key
  ([ADR 0004](../decisions/0004-identity-keys.md)); end-to-end encryption with MLS
  via `openmls` [ADR 0005](../decisions/0005-openmls-end-to-end-encryption.md); deletion is best effort
  ([ADR 0011](../decisions/0011-best-effort-deletion.md)).
- **No Automerge:** signed profile versions, append-only messages ordered by a
  hybrid logical clock ([ADR 0010](../decisions/0010-data-sync-without-automerge.md)).
  Signed profile versions (`rust/profile`) and the clock (`rust/messaging`) are implemented.
- **Delivery:** direct push, else an LRU store on bootstrap nodes; records
  replicated whole to 5 points, erasure coding (K ≤ 6, M = 4) only for media above 1 MiB
  ([ADR 0009](../decisions/0009-message-delivery-and-storage.md)).
- **Video:** one-to-one, always end-to-end, libwebrtc via FFI
  ([ADR 0013](../decisions/0013-video-calls-one-to-one.md)).

Open design choices:

- NAT traversal for calls (TURN nodes). Messaging peers behind NAT reserve circuit relay v2
  slots on `dyappd` nodes with the `relay` role and try DCUtR hole punching
  ([circuit relay rationale](p2p-networking.md#why-peers-use-circuit-relay-v2)).
- Video signaling channel (over bootstrap, over QUIC, or other).
- Replication between bootstrap nodes.
- Local at-rest storage and its encryption on each platform.
- Authentication of bootstrap API clients.

## Data flows

**Today:** apps exchange end-to-end encrypted pair/group messages and reactions through the shared
Rust client and bootstrap mailboxes. Unit and integration tests cover in-process flows, while
loopback jobs exercise actual app-to-app delivery, restart and replay through `dyappd`.

**Target message flow (planned):**

1. Sender appends the message to the conversation's local append-only log,
   stamps it with a hybrid logical clock and encrypts the body (`messaging`).
2. If the recipient is reachable, the message is sent over libp2p (`p2p-net`).
3. Otherwise it is stored on bootstrap nodes and fetched later by the
   recipient over `/dyapp/mailbox` from the selected bootstrap nodes.
4. The recipient acknowledges; the sender retries from its offline queue
   until then. Delivery is best effort: an LRU-evicted message is lost unless
   the sender retries.

## Fault tolerance

- **Today:** bootstrap nodes replicate profiles, mailboxes and media to DHT holders, repair replicas,
  retry client outbox writes and expire envelopes and profiles on their configured schedules.
- **Target:** acknowledgements, sender-side retries and store-and-forward via
  bootstrap nodes ([ADR 0009](../decisions/0009-message-delivery-and-storage.md));
  delivery stays best effort. Replication guarantees are documented in
  [Bootstrap Servers](bootstrap.md).

## Scalability

DHT lookup and replica repair are implemented. No scalability claims are made; bootstrap capacity
has not been measured.

## Roadmap

The roadmap is tracked in GitHub Issues, not in this document.

## See also

- [P2P Networking](p2p-networking.md)
- [Bootstrap Servers](bootstrap.md)
- [Encryption](../security/encryption.md)
- [Privacy and Metadata Visibility](../security/privacy.md)
