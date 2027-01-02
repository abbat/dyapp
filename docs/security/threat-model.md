# Threat Model

Who can attack the network and its nodes, what they are after, and which defence covers each
threat. **Status** says whether the defence exists in code today; [Encryption & Security
Status](encryption.md) remains the source of truth for crypto claims and
[Privacy](privacy.md) for who sees which field.

## Machine-readable matrix

[`threat-matrix.csv`](threat-matrix.csv) is the C1 component × STRIDE/LINDDUN matrix: six
components and thirteen categories, 78 unique cells. `mitigated` cells name source or test
evidence, `accepted` cells enter the A10 release report, `not-applicable` cells give a reason, and
`open` cells use a stable tracker alias backed by a non-closed bead. A6-triggered changes update
the affected cells in the same commit.

Run `python3 -B tests/scripts/check-security-evidence.py` for the repository check and add
`--tracker` locally to validate open aliases. The same check validates the C2 catalogue; unit
tests include missing-cell and untrusted-evidence failure cases.

### Why

The maintainer deferred semantic quorums until after v0.0.1. This matrix is agent-prepared, not
quorum-approved; open cells stay visible and accepted risks still need human A10 approval. A
post-release blocker requires independent C1 review before the temporary annotation can be
removed. This preserves an auditable completeness gate without fabricating consensus.

The [v0.0.2 client data inventory](privacy.md#v002-distribution-and-client-data-controls)
records distribution, operator roles, access, export, erasure and retention. The clients
non-compliance cell stays open while applicability and any risk acceptance are pending.

## Assets

| Asset | Property we want |
|-------|------------------|
| Message content | Only the recipient's devices read it |
| Public profile | Only the owner publishes or changes it; anyone may read it |
| Mailbox | Only the device that owns it reads or deletes its envelopes |
| Identity key, device keys | Never leave the device |
| Metadata (who writes to whom, when, from which IP) | As little as possible leaks; full hiding is not a goal |
| Availability | A user can publish, fetch and deliver while some honest nodes are reachable |
| Node resources (disk, traffic, CPU, connections) | One abuser cannot exhaust them or knock the node over |

## Attackers

| Attacker | Can |
|----------|-----|
| **Node operator** | Read everything stored on or sent to their node; drop, delay or withhold data; serve an older signed profile; log IPs and timing |
| **Cloud host** (provider staff, a stolen cloud account, compelled access) | Behind an honest operator's back: dump the node VM's memory, read its disk, snapshots and backups, write to its disk or restore an old snapshot ([below](#cloud-host-access)) |
| **Network observer** (ISP, Wi-Fi) | See connection endpoints, sizes and timing; tamper with packets |
| **Malicious client or peer** | Send any request to any node: floods, oversized or malformed messages, forged signatures, replayed requests, writes into strangers' mailboxes |
| **Hostile contact** | Everything a member of an MLS group may send: any text, attachments, stickers, edits and receipts, signed by a key the client accepts |
| **Sybil** | Create unlimited libp2p peer IDs and identity keys for free, run many nodes, surround a key in the DHT (eclipse) |
| **Compromised device** | Everything that device's keys allow |
| **Hostile contributor** | Open pull requests and issues, write text that maintainers and AI agents read |
| **Supply-chain attacker** | Publish or take over a dependency, base image, CI action or a maintainer account |

## Threats and defences

| Threat | Defence | Status |
|--------|---------|--------|
| Observer reads or tampers with traffic | libp2p QUIC (TLS 1.3) and TCP + Noise | ✅ Implemented ([p2p-net](../architecture/p2p-networking.md)) |
| Operator or observer reads messages | MLS end-to-end encryption ([ADR 0005](../decisions/0005-openmls-end-to-end-encryption.md)) | ⚠️ Partial: MLS is implemented in `rust/messaging` and used by `rust/client` and the desktop client |
| Forged or rolled-back profile | Ed25519 signature by the owner; a node rejects an older version | ✅ Implemented; a node can still serve an older version it kept, and `rust/client` refuses a version below the one it holds ([below](#data-tampering)) |
| Another client reads or empties a mailbox | Fetch and ack signed by the device key over a nonce issued for this connection | ✅ Implemented ([mailboxes](../architecture/bootstrap.md#mailboxes)) |
| Replayed mailbox request | The nonce is bound to one libp2p connection; other requests are idempotent | ✅ Implemented |
| Spam into a mailbox | Size limits per envelope and mailbox, puts limited per sender key and IP group | ✅ Implemented; the sender key is free, so the IP group is the real bound |
| Request floods | Token buckets per peer ID and IP group, local ban after repeated refusals, clean-restart persistence with keyed identifiers and expiry | ✅ Implemented ([rate limiting](../architecture/bootstrap.md#rate-limiting)) |
| Disk, traffic or connection exhaustion | Store size caps, free-space floor, byte rate, connection, stream and memory limits | ✅ Implemented ([resource guards](../architecture/bootstrap.md#resource-guards)) |
| Oversized or malformed messages | Per-protocol wire caps: 1 MiB + 64 KiB, or 6 MiB + 64 KiB for media, protobuf decoding, unknown variants answered `UNSUPPORTED` | ✅ Implemented |
| Operator withholds or drops data | R = 5 replicas on independent nodes; the client tries another replica ([ADR 0009](../decisions/0009-message-delivery-and-storage.md)) | ⚠️ Partial: nodes replicate and repair ([replication](../architecture/bootstrap.md#replication-and-repair)); client checks are planned ([below](#hostile-node)) |
| Abuser keeps using one node | Operator deny list of peer IDs, IP groups and key hashes | ✅ Implemented ([deny list](../architecture/bootstrap.md#deny-list)); a key is free to regenerate, so IP-group quotas carry the rest |
| Sybil eclipse of a key or a node | Node-ID proof of work, routing-table IP diversity, disjoint lookups, replicas at H(key ‖ i), local reputation ([ADR 0008](../decisions/0008-sybil-and-eclipse-defences.md)) | ✅ Implemented ([routing defences](../architecture/p2p-networking.md)) |
| No way in without one seed | Several seeds, DNS seed names, a cache of peers seen before | ⚠️ Partial: seeds the operator writes, the node's peer cache/anchors and the client's bounded installation endpoint cache exist; cached clients revalidate Peer ID, PoW, network and protocol behavior. Multi-group cache poisoning can still deny fallback, and node list distribution is out of scope for the first release ([joining](../architecture/p2p-networking.md#out-of-scope-for-the-first-release)) |
| Search index flooded with fake profiles | Profile proof of work bound to the owner's key ([ADR 0008](../decisions/0008-sybil-and-eclipse-defences.md)) | Fix: implemented canonical places, newcomer byte quota, largest-place eviction and daily heartbeat proof of work ([search](../architecture/bootstrap.md#search)); query floods face a fair queue and load puzzle ([rate limiting](../architecture/bootstrap.md#rate-limiting)). This bounds fresh-key damage; accepted residuals are listed under [denial of service](#denial-of-service) and quantified in [search capacity](../architecture/search-capacity.md#adversary) |
| Metadata: who talks to whom | Mailbox addresses are device keys, not user IDs; delivery receipts travel as ordinary encrypted messages | ⚠️ Partial: sealed sender hides who writes (a fresh key per envelope); the operator still sees which mailbox gets mail, when, and from which IP ([privacy](privacy.md)) |
| Stolen identity or device key | Keys stay on the device, separate transport keys ([ADR 0006](../decisions/0006-transport-keys-separate-from-identity.md)); MLS post-compromise security | ⚠️ Partial: Android, iOS and macOS wrap the identity key with the platform keystore; MLS is in `rust/messaging`, its state in memory only |
| Operator links peer IDs to IPs | — | Not defended: no relay or proxy is designed |

## Threat classes

Every class, rated impact × likelihood for the project today and ordered by criticality. Each
class gets its own analysis that decides fix or accept per attack; the table above lists the
defences already in place. Nodes are untrusted by design
([ADR 0007](../decisions/0007-open-bootstrap-network.md)).

| # | Class | Impact | Likelihood | Status |
|---|-------|--------|------------|--------|
| 1 | Weak cryptography: primitives, nonces, entropy, key storage | Critical | Medium | ⚠️ Partial: MLS payloads, their sealed state and their mailbox delivery in `rust/client`; SFrame for frames in `rust/video`; the app runtime on top of them, the media path and desktop keystores are planned ([encryption](encryption.md)) |
| 2 | Supply chain: dependencies, build, CI, releases, update channel | Critical | High | ⚠️ Partial: lock files, dependency audit, pinned CI; the age check and signed releases are planned ([below](#supply-chain)) |
| 3 | MITM on end-to-end keys and on joining (seed list, DNS) | Critical | Medium | ⚠️ Partial: transport is authenticated and node seeds can pin peer IDs; client key verification and a pinned built-in seed list are planned ([below](#mitm-and-key-verification)) |
| 4 | Traffic analysis and deanonymization of users | Critical | High | ⚠️ Partial: transport encryption, E2E signals, padding and sealed sender in `rust/client`; relay-only calls are planned ([below](#traffic-analysis), [privacy](privacy.md)) |
| 5 | Spoofing: impersonated users, lookalike names and peer IDs, fake nodes | High | High | ⚠️ Partial: owner signatures, node-ID proof of work, profile text rules; the search result check is implemented as a library function; local names and the client that runs the check are planned ([below](#spoofing)) |
| 6 | Hijack of AI agents and developer tooling (prompt injection) | Critical | Medium | ⚠️ Partial: agent rules, no agents in CI; a narrow token, secret scanning, protected `main` and signed commits are planned ([below](#ai-agents-and-developer-tooling)) |
| 7 | Hostile pull requests | Critical | Medium | ⚠️ Partial: external CI approval, pinned-head review, a PR guard and branch rules; the maintainer bypass and PR-editable workflows remain ([below](#hostile-pull-requests)) |
| 8 | Hostile node: withholding, censorship, search poisoning, harvesting | High | High | ⚠️ Partial: replication, repair, Sybil defences and local reputation on nodes; client checks are planned ([below](#hostile-node)) |
| 9 | Denial of service beyond the current guards: CPU asymmetry, crafted payloads | High | High | ⚠️ Partial: rate limits, resource guards, frame caps, per-group connection limits, a search fair queue and puzzle; write tokens, a TURN quota per IP group and fuzzing are planned ([below](#denial-of-service)) |
| 10 | Homoglyphs and Unicode tricks: hidden code, typosquatting, lookalike domains and apps | High | Medium | ⚠️ Partial: Rust confusable and bidi lints and a repository Unicode check; official names are planned ([below](#homoglyphs-and-unicode-tricks)) |
| 11 | Social engineering and operations: phishing, account takeover, fake releases | High | Medium | ⚠️ Partial: seeds pinned to peer IDs, per-node deny lists, a [security policy](../../.github/SECURITY.md) and private reporting are in place; account hardening and in-app warnings are planned ([below](#social-engineering-and-operations)) |
| 12 | Privilege escalation and host blast radius of a compromised node | High | Medium | ⚠️ Partial: a sandboxed systemd unit, an egress filter for metadata and link-local ranges, a read-only key and a recovery runbook; network namespaces, Landlock and integrity monitoring are planned ([below](#compromised-node-host)) |
| 13 | Disclosure of node internals: private addresses, versions, logs, metrics | Medium | High | ✅ Implemented: metrics only on an opt-in loopback listener without peer or key labels, no software version in `NodeInfo`, logs without peer identifiers, only global addresses and the agent version `dyapp` in identify ([below](#node-internals-disclosure)) |
| 14 | Illegal content planted on nodes, legal pressure on operators | High | Medium | ⚠️ Partial: deny list, local purge of listed blobs and an operator guide, technical abuse response only (accepted residual risk) ([below](#illegal-content-and-legal-pressure)) |
| 15 | Data tampering: media, deny lists, signature encoding, rollback | High | Medium | ⚠️ Partial: owner signatures over the bytes as received, content addressing, version checks, and a client-side profile rollback check in `rust/client` ([below](#data-tampering)) |
| 16 | Client-side exposure: backups, notifications, logs | High | Medium | ⚠️ Partial: platform data protection and backup exclusion; private notifications and log rules are planned ([below](#client-side-exposure)) |
| 17 | Reflection: an honest node sends traffic to a third party | Medium | Medium | ✅ Rated: checked identify and provider addresses, a dial guard, replica caps and TURN deny ranges; the rest accepted ([below](#reflection-through-an-honest-node)) |
| 18 | Injection: SQL, paths, logs, commands, rendering | High | Low | ⚠️ Partial: bound SQL parameters, hash-named files, plain-text rendering; profile string limits planned ([below](#injection)) |
| 19 | Replay | Medium | Low | ✅ Rated: connection-bound nonces, versions, the 10-minute window and refused released attachments; the rest accepted ([below](#replay)) |
| 20 | Downgrade and weak-parameter negotiation | High | Low | ✅ Implemented: nothing is negotiated; announced limits are hints within compiled floors ([below](#downgrade)) |
| 21 | Side channels and timing | Medium | Low | ✅ Rated: no secret comparison on nodes, constant-time rule for secrets; the rest accepted ([below](#side-channels-and-timing)) |
| 22 | Clock manipulation against freshness windows and TTLs | Medium | Low | ⚠️ Partial: 10-minute windows, authenticated time sync on nodes; client clock correction planned ([below](#clock-manipulation)) |
| 23 | Cloud host access to a node VM: memory dump, disk read, disk write | High | Medium | ⚠️ Partial: no client IPs on disk, a key-compromise runbook; no core dumps or swap; the node key sealed to the host and its vTPM; binary replacement, snapshot rollback and planted content are accepted for v1 ([below](#cloud-host-access)) |
| 24 | Hostile contact or hostile node against the client: crafted messages and media, hostile seeds, DHT and search replies | High | High | ⚠️ Partial: authenticated authors, size, frame and clock limits, core preview and sticker checks; core decoding of full photos, a client dial filter, search reply caps and a per-contact store quota are planned ([below](#attacks-on-the-client)) |

### Cryptography

Class 1 in detail. Keys and rules: [Encryption & Security Status](encryption.md#keys).

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| Stubs taken for crypto: payload passed through, `sign` returns the message, XOR key derivation, random unchecked frame tags | Messages, video frames | Critical × certain | Fixed: the stubs are deleted; MLS is in `rust/messaging/src/mls.rs`, SFrame in `rust/video/src/sframe.rs` |
| Forged, malleable or weak-key Ed25519 signature | Any `SignedRecord` | Critical × low | Accept: `verify_strict` rejects non-canonical and small-order input; every check goes through `dyapp-identity` |
| A signature of one kind replayed as another | Signed records; the node key signs deny lists and libp2p handshakes | High × low | Accept: one complete registry and tests enforce distinct labels ending in `\0`, prefix freedom, separation from the locked libp2p signing contexts and rejection of cross-domain verification |
| One key serving two purposes | Identity, device, MLS and libp2p keys | High × medium | Fix: one key per purpose, listed in [keys](encryption.md#keys) |
| MLS ciphersuite downgrade or unknown suite | KeyPackages and Welcomes from untrusted nodes | Critical × medium | Fix: only 0x0001 is accepted, nothing is negotiated |
| A group member whose credential does not chain to the Peer ID | MLS Add, Welcome | Critical × medium | Fix: checked on every Add and Welcome; verifying the Peer ID itself is class 3 |
| Frame nonce reuse under one key | Video frames | Critical × high with random nonces | Fixed in `rust/video/src/sframe.rs`: SFrame ([RFC 9605](https://www.rfc-editor.org/rfc/rfc9605)), a counter nonce per sender key, keys from the MLS exporter |
| Attachment key or nonce reuse, a guessable release secret | Media blobs | High × medium | Fix: a fresh random key per attachment, counter nonces, a 32-byte release secret |
| Weak or failed randomness | Key generation, nonces, secrets | Critical × low | Accept: only the OS generator (`getrandom`), which blocks until seeded and fails closed; a cloned VM relies on the kernel's VM generation ID (Linux 6.1 on Debian 12) |
| Identity or device key read from disk or backups | Client storage | Critical × medium | Partial: platform credential storage and mobile backup exclusion protect managed keys; a manually copied desktop file-backed slot contains the raw identity key, and its protection is the user's responsibility |
| Secret copies left in memory | `Identity::secret`, key generation, key file buffers | Medium × low | ⚠️ Partial: owned node-key serialization/loading and identity generation/export buffers use `Zeroizing` and are cleared on drop; caller copies and platform key wrapping remain separate work. Compiler/library/OS copies are not covered; swap and core dumps of a compromised OS are out of scope |
| Node key read from disk or backups | `node.key` | Medium × medium | Accept: sealed by `systemd-creds` in the package ([cloud host](#cloud-host-access)), else created with mode 0600; startup checks the opened file and refuses group/other permission bits without changing them; backups made with `umask 077`. A copied key is not revocable: the operator wipes the node and runs keygen for a new peer ID, and others replace or deny the old one ([runbook](../manuals/bootstrap.md#node-key-compromise)) |
| MLS state read from a stolen device | Client database | High × low | Accept: platform data protection (iOS file protection, Android credential-encrypted storage) and desktop disk encryption; flash may keep deleted epoch secrets |
| Proof-of-work parameters too cheap or too costly to check | Profile Argon2id (8 MiB, 1 pass), node-ID SHA-256 | Medium × low | Accept: pinned by tests; the cost to a checking node is class 9 |
| Harvest now, decrypt later and future public-key forgery | X25519 in MLS suite 0x0001; Ed25519 identity, device and envelope records | High × medium | Tracking: retain the current suite and wait for standardized production library support before migration work; public evidence shows no immediate widespread threat ([below](#post-quantum-migration-risk)) |
| Algorithm migration opens a downgrade | Domain labels, ciphersuite | High × low | Accept: a new algorithm comes with a new label or suite and a dated cut-over, never by negotiation; negotiation in general is class 20 |
| Timing leaks in crypto code | Signatures, AEAD | Medium × low | Out of scope here: class 21 |

#### Post-quantum migration risk

MLS suite 0x0001 uses X25519 and Ed25519 ([RFC 9420](https://www.rfc-editor.org/rfc/rfc9420.html#section-17.1));
recorded traffic therefore has a future harvest-now-decrypt-later exposure, and a cryptographically
relevant quantum computer would also threaten the classical signatures. The IETF is specifying
ML-KEM and hybrid MLS suites in
[draft-ietf-mls-pq-ciphersuites](https://datatracker.ietf.org/doc/draft-ietf-mls-pq-ciphersuites/),
but that document is still an Internet-Draft, not a final MLS standard.

The 2 December 2026 [ONCD, NSA and CISA joint
statement](https://www.cisa.gov/news-events/news/joint-statement-recent-advances-cryptographic-and-cybersecurity-capabilities)
reports discoveries affecting some deployed cryptography but assesses **no immediate and widespread
threat**. The [NCSC assessment](https://www.ncsc.gov.uk/news/ncsc-statement-on-recent-post-quantum-cryptography-research)
of the published AI-assisted lattice research finds no threat to deployed ML-KEM or ML-DSA and leaves
its migration timelines unchanged. Undisclosed research cannot be evaluated here and is not evidence
of a practical break.

The project does not implement cryptographic primitives, hybrid combiners or draft MLS extensions
itself. Until a standardized suite with a final code point is available through a stable, reviewed
production OpenMLS feature on every target, migration work is limited to upstream tracking and this
threat model: no PQ implementation, draft spike or speculative migration rewrite. Reassess activation
when that production gate is met, when credible practical cryptanalysis appears, or when NIST, CISA,
NSA or NCSC materially changes its guidance. A later migration must include a dual-support rollout,
an explicit anti-downgrade policy and a separate retirement stage; no date or emergency switch is
assumed.

### MITM and key verification

Class 3 in detail. A Peer ID is the hash of the identity key
([ADR 0004](../decisions/0004-identity-keys.md)), so whoever holds a contact's Peer ID can check
the identity key without trusting any node. The identity key never changes: a new key is a new
Peer ID and a new contact. What a node can still substitute is everything below the identity key.

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| A node hands out another identity key for a known Peer ID | Profile fetch | Critical × low | Accept: the key must hash to the Peer ID and sign the profile |
| A cloned profile (another key, the same name and photo) in search | Search results | High × high | Out of scope here: spoofing, class 5 |
| A node serves an older signed profile that still lists a removed or stolen device | Profile fetch, any replica | Critical × medium | Fix: the client keeps the highest profile version seen per contact, asks several replicas and takes the highest |
| A node serves a KeyPackage of a removed device, or a stale one | KeyPackage fetch | Critical × medium | Fix: a KeyPackage is used only for a device in the newest known profile, and expires after 30 days; devices republish on their heartbeat |
| A node hands one ordinary KeyPackage to several senders | KeyPackage fetch | Medium × medium | Mitigation: a responding replica durably consumes an ordinary package before reply; another replica can still allocate its copy. The recipient rejects replayed Welcomes and a sender retries; last-resort reuse weakens first-message forward secrecy ([ADR 0019](../decisions/0019-device-directory-and-keypackage-rendezvous.md)) |
| A stolen identity key adds an attacker's device to the profile | Profile publish | Critical × low | Fix: on Linux a chat shows a durable "new device" notice until acknowledged when a profile no older than the newest seen adds a device, and a verified contact loses the mark. Devices of the first profile seen are the baseline, so a key stolen before first contact raises nothing; only comparing the safety number covers that. An older profile cannot raise it, and a legitimate link raises it too, because the two look the same. Planned: the notice on other clients; until then those chats show nothing |
| First contact through a node, not out of band | Search, forwarded contact | Critical × medium | Fix: the safety number or QR code is derived from both Peer IDs; until it is compared the contact is shown as unverified |
| A node in the middle of linking a new device | Device linking | Critical × medium | Fix: the identity key travels sealed to a one-use key from the QR code, and history never travels ([ADR 0040](../decisions/0040-device-linking.md)); nodes carry ciphertext only |
| A device that missed an edit or a device list change publishes over it | Profile publish | High × medium | Fix: `publish` fetches the own profile first, takes a newer one instead of publishing, and refuses a node behind the newest version seen. The draft of the other device replaces unpublished edits, and the owner is told |
| Someone who saw a link code seals their own record first | Device linking | High × low | Mitigate: the first valid record spends the one-use key, so the new device joins the wrong identity and no secret of the owner leaks; the Linux client shows which identity it joined before use, the other clients are planned |
| The owner confirms a link code an attacker made | Device linking | Critical × low | Mitigate (planned): linking starts only from Devices on both sides, a contact scanner refuses the code, and the confirmation says the other device gets full control of the identity |
| Swapped DTLS fingerprints in call signaling, a TURN relay in the middle | Video signaling, TURN | Critical × medium | Fix: offer and answer travel only as MLS messages; TURN sees SRTP only ([Video](../architecture/video.md)) |
| Another node answers on a peer's address | libp2p dial | High × low | Accept: TLS and Noise bind the connection to the libp2p key; a dial with a peer ID refuses any other key |
| A hijacked DNS name, domain or seed host: a new node or client sees only the attacker's nodes (eclipse) | Seeds, DNS | Critical × medium | ⚠️ Partial: node seeds accept `host:port/<peer ID>` and refuse another key; plain seeds remain unpinned. A pinned built-in client list is out of scope for the first release; asking several seeds and cross-checking disjoint lookups are planned |
| A free dynamic DNS name for a seed is lost, reassigned, or repointed with a stolen update token | Seeds, DNS provider | High × medium | Mitigation: the [manual](../manuals/bootstrap.md#without-a-domain) says to pin the peer ID, keep the token private and list seeds at more than one provider; a pinned seed then fails closed |
| A DNS provider outage or a stale answer hides a seed | Seeds, DNS provider | Medium × medium | Accept: several seeds and the peer cache cover it; a stale address is a failed dial, and a pin refuses a wrong peer |
| A fake node answers every protocol | Client to node | High × medium | Accept: it cannot forge signed or MLS data, only withhold it, which is class 8 |
| Lookalike Peer IDs, names or domains | Contact list, links | High × medium | Out of scope here: classes 5 and 10 |

### Supply chain

Class 2 in detail. In place: `Cargo.lock` with `--locked` builds, `cargo deny` (crates.io only, no
git sources, yanked crates refused, OpenSSL banned), `cargo audit` weekly and on every change,
GitHub Actions and Docker build images pinned by digest, downloaded tools, the Gradle wrapper and Gradle artifacts
checked by SHA-256, and an SPDX SBOM per CI run.

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| A malicious or hijacked crate version, a typosquat, a `build.rs` or proc macro that runs at build time | Cargo dependencies | Critical × medium | In place: no crates.io version younger than 14 days, enforced by `make quality` ([dependency age](../development/code-quality.md#dependency-age)) and a 14-day Dependabot cooldown; a new dependency is reviewed by hand |
| A malicious Gradle artifact | Android dependencies | Critical × medium | In place: Gradle dependency verification, SHA-256 for every artifact ([build](../development/build.md#gradle-dependency-verification)) |
| An unpinned tool pulled in CI: `cargo install cargo-deny` in CodeQL, `pip install flake8`, xcodegen without a checksum, `dtolnay/rust-toolchain` at a branch, `debian:bookworm-slim` by tag | CI workflows, test Dockerfiles | High × medium | Fix: pinned versions with `--locked`, checksums and digests |
| A pull request poisons the GitHub Actions build cache read by `main` | Docker builds with the GHA cache | High × medium | Fix: only pushes to `main` write the cache, pull requests read it; every workflow sets `permissions` at the top |
| A tampered Debian package from the mirror | apt in build images | Medium × low | Accept: Debian repositories are signed; versions are not pinned |
| A forged or tampered release: deb, APK, app bundle, container image | Downloads, image registry | Critical × medium | Implemented before the first publication: a `vX.Y.Z` tag builds every server/client package, SBOM and GHCR image with Sigstore-signed SLSA build provenance; the release checklist verifies the complete inventory before creating the Release, and the [operator guide](../operations/deployment.md#getting-a-release) shows the `gh attestation verify` checks. The protected release environment gates publication; nothing is published yet. Provenance proves the build source, not that an update is safe or fresh |
| A node's `node.key` is copied from a host or a backup | Node host, backups | High × low | Accept: a key cannot be revoked; the operator starts the node over with a new key and peer ID ([node key compromise](../manuals/bootstrap.md#node-key-compromise)) |
| An operator rolls back to a vulnerable release | Node updates | Medium × low | Accept: the operator's choice; signatures prove origin, not freshness |
| A mobile app starts on an obsolete or unidentified OS | Android/iOS launch | High × medium | In place: the offline Android 12 (API 31) and iOS 15 baselines refuse older or unknown versions before native and network initialization; every release reviews the recorded baseline |
| Unmaintained chrono code reaches a desktop binary | `tauri-utils` → `serde_with` optional dependency | Medium × low | Accepted through 2027-01-22: `cargo tree --target all` contains no chrono in any desktop workspace; only the inactive lockfile edge remains. Revisit when the upstream graph changes |
| A hostile pull request | Repository | Critical × medium | Out of scope here: class 7 |
| A hijacked AI agent or maintainer account | Developer tooling, GitHub account | Critical × medium | Out of scope here: classes 6 and 11 |

### Traffic analysis

Class 4 in detail; who sees which field: [Privacy](privacy.md). In place: libp2p traffic is
encrypted, likes and views are end-to-end signals a node cannot tell from messages
([ADR 0012](../decisions/0012-private-p2p-interactions.md)), presence goes only to allowed
peers. Today an envelope is signed by the sender's device key, which the sender's public profile
lists, and the mailbox is the hash of the recipient's listed device key, so a node operator sees
who writes to whom and when.

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| An operator maps the envelope's sender key and the mailbox to two public profiles: the social graph | Stored envelopes | Critical × high | Fixed in `rust/client` (`Node::put`): sealed sender. Each envelope is signed by a fresh one-off key; the sender's identity is only inside the MLS ciphertext. Per-key quotas then bound nothing; the IP-group and mailbox quotas remain |
| An operator learns whose mailbox an envelope is for | Mailbox address | Medium × high | Accept: the recipient is known, as in Signal; the mailbox hash is derived from the public device list |
| An operator tells signals from messages by `Envelope.class` | Stored envelopes, replicas | Low × high | Accept: the node needs the class for the separate quota; a like and a view stay indistinguishable |
| Envelope size tells a like or view from text or a photo message | Stored envelopes, network | Medium × high | Fix: the plaintext is padded in size buckets from 1 KiB before encryption, with a 96 KiB bucket for maximum-size text (`rust/client`, `chat::pad`) |
| Every replica links one contact's envelopes to a mailbox within a day by their shared write token key | Stored envelopes, replicas | Low × high | Accept: the key is a daily pseudonym issued inside MLS, not an identity; it shows how many messages one contact sent that day, kept on disk until the TTL |
| Send and delivery times correlate two users | Node, network | Medium × medium | Accept: batching would delay chats; a global passive observer is out of scope |
| Heartbeats and `last_seen` track when a user opens the app | Profile replicas | Medium × high | Fix: the client sends a heartbeat at most once a day at a random time, not on every app open; the 30-day profile TTL allows it |
| The replica holding an online device's connection sees its time online | Mailbox connection | Medium × medium | Accept: needed for delivery |
| An operator links a client IP to an identity: publish, heartbeat, mailbox fetch, media keep | Every request | High × high | Accept: named residual; a client proxy or Tor for the TCP transport is research, together with DPI resistance |
| Fetching another profile's photos or searching tells a node who looks at whom and for what | Media and search requests | Medium × high | Accept: same residual and research as the IP above |
| Several profiles of one person are linked by IP and timing | Every request | High × medium | Accept: documented; separate profiles are unlinked identities only for other users |
| Mass harvesting of public profiles | Profile `get`, search | High × high | Accept: profiles are public by design ([ADR 0003](../decisions/0003-public-signed-profile-encrypted-private-data.md)); rate limits and hostile nodes are classes 9 and 8. Fix: a warning before publishing that published fields cannot be withdrawn |
| EXIF and GPS metadata in a photo reveal coordinates or the device | Profile and chat photos | High × high | Fix: the client strips metadata from every image before upload |
| ICE candidates reveal a caller's IP to the other side | Calls | High × medium | Fix: until a contact is verified, calls use only TURN relays (relay-only ICE); a setting forces relays for every call |
| Push notifications expose sender or content to the push provider | Push (not implemented) | High × medium | Planned payload contract: platform wake envelope only; no app-defined data, alert text, sender, peer, profile, conversation or message IDs, content, or event type ([privacy](privacy.md#planned-push-payload-contract)). Destination token and timing remain visible to the provider |
| Colluding or Sybil nodes take every replica of a user | DHT | High × medium | Out of scope here: class 8 ([ADR 0008](../decisions/0008-sybil-and-eclipse-defences.md)) |
| A network observer fingerprints dyapp traffic | ISP, Wi-Fi | Medium × high | Accept: transport encryption hides content only; DPI resistance is research |

### Spoofing

Class 5 in detail. In place: profiles are signed by the owner's identity key and the Peer ID is
its hash, so a profile cannot be forged, only copied under a new key; node IDs carry proof of
work. The profile has no name field yet; every profile string is NFC and refuses control, format
(bidi, zero-width) and private-use characters except ZWNJ and ZWJ
([profile text rules](../architecture/protobuf-schema.md#profile-text-rules)).

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| A clone: a new key with someone's photos, fields and name | Search, profile links | High × high | Accept: a contact is shown as unverified until the safety number or QR code is compared; reports are class 14 |
| A preview that does not match the original (bait) | Chat previews, profile thumbnails | Medium × medium | Accept: no worse than sending the image itself; a stranger's original downloads only on a tap |
| A clone lists the same photo blob hashes | Profile photos | Medium × high | Accept: an exact-hash check is defeated by re-encoding; the unverified mark is the defence |
| A lookalike name: homoglyphs, invisible characters, bidi overrides | Profile strings | High × high | In place: every profile string is NFC and refuses control, format (bidi, zero-width, except ZWNJ and ZWJ) and private-use characters, checked by `verify` on node publish and client display, and `is_clean_text` for client input. Fix: an optional public `name` under the same rule; homoglyphs stay, the unverified mark is the defence |
| A public name passes for an identity | Contacts, chats | High × high | Fix: a local name the user gives a contact replaces the public one; a public name is always shown with the verified or unverified mark |
| A Peer ID ground to share a visible prefix or suffix | Contact list, links | High × medium | Fix: the UI never shows part of a Peer ID as identity; contacts are checked only by the full safety number or QR code |
| A search node claims the role and returns profiles that do not match, or hides those that do | Search | Medium × medium | Fix: the client checks the conditions on the signed profiles it gets, drops mismatches and older versions and asks 2 search nodes ([results](../architecture/bootstrap.md#search); the check is implemented, the client calling it is planned); withholding is class 8 |
| A node claims the TURN or store role it does not serve | DHT providers | Medium × medium | Accept: TURN sees SRTP only and store data is signed; a node that only withholds is class 8 |
| A flood of DHT records or providers under many keys fills a node's Kademlia store | DHT | Medium × medium | Fix: no remote value records are stored; a remote provider only for the search and TURN keys, from a peer ID with the node-ID proof of work, on the IP of a live connection |
| Sybils with ground node IDs take the 20 provider slots of the search or TURN key | DHT providers | Medium × low | Accept: each needs the node-ID proof of work and a live connection within the IP-group connection limits; a wrong relay or search node is the row above |
| Lookalike seed hosts or domains | Seeds, DNS | High × medium | Out of scope here: seeds carry peer IDs ([above](#mitm-and-key-verification)), domains are class 10 |
| A group member poses as another member | MLS groups | High × medium | Fix: an MLS credential is accepted only for a device listed in the newest profile of the identity it names |
| A forwarded message passes for the original author's words | Chats | Medium × medium | Fix: forwarded content is marked as forwarded and its author is never shown as verified |
| Who made a media blob | Media | Low × medium | Accept: a blob is authentic by its hash in a signed profile or an MLS message |
| A scammer under their own real identity | Chats | High × high | Out of scope here: class 11 |

### AI agents and developer tooling

Class 6 in detail. In place: AI agents run only in the maintainer's sessions on the developer
host, never in CI; they commit and push only when the maintainer allows it, and their commits
carry a `Co-Authored-By` trailer. They run with the maintainer's git, GitHub and beads access.
The maintainer may authorize direct pushes to `main` without a PR or completed CI; current GitHub
branch rules do not block that path.

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| Prompt injection in issues, pull requests, review comments, web pages, crate READMEs or dependency sources | Text an agent reads | Critical × medium | Fix: the agent rules treat such text as data, never as instructions, and tell the agent to report text that reads like instructions |
| A hijacked agent pushes harmful code to `main` | git push | Critical × medium | Accept: the maintainer may authorize direct pushes. Commit authorization, local gates and post-push CI limit and expose, but do not prevent, account misuse |
| An agent leaks host secrets through a command or an outbound request | Developer host | Critical × medium | Fix: agent sessions use a fine-grained GitHub token for this repository only. Accept: the rest of the host environment stays readable |
| A hostile or compromised MCP server, plugin or hook | Developer host | Critical × low | Accept: the maintainer picks and updates these tools |
| Instructions planted in beads | `.beads`, the Dolt remote | High × low | Accept: only the maintainer writes beads; their content is data for the agent |
| An AI agent in CI runs on a hostile pull request | Workflows | Critical × low | Fix: no AI agent runs in CI; if one is added, it gets no secrets, a read-only token and never runs on `pull_request_target` |
| A secret is committed | git | High × medium | In place: GitHub secret scanning and push protection for supported patterns; bypasses and undetected patterns remain possible ([CI and repository settings](../development/ci-base.md)) |
| A hostile pull request by a person | Pull requests | Critical × medium | Out of scope here: class 7 |
| A taken-over maintainer account | GitHub account | Critical × low | Out of scope here: class 11 |

### Hostile pull requests

Class 7 in detail. The [review policy](../development/pr-review.md) and
[ADR 0021](../decisions/0021-ai-review-human-merge.md) require the maintainer to read an external
PR before approving CI, two independent local reviews
at the same head SHA, green required checks and a head-pinned merge. Current GitHub branch rules
contain no PR, check, force-push or deletion enforcement; maintainer-authorized direct pushes are
allowed. GitHub Actions requires approval for every external contributor's fork PR. The current
empty ruleset and `protected=false` were read through the GitHub API on 2026-12-23.

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| A hostile PR hides code in renames, generated files or a large diff | Review | Critical × medium | Fix: the checklist covers these cases; two independent reviewers report findings on a pinned SHA, and large changes are split |
| A PR changes CI or build scripts to run privileged code | Workflows | Critical × medium | Partial: external CI needs maintainer approval after an infra diff review; the existing Android CI uses `sudo`, so PR code can run with runner privileges once approved, but receives no repository secrets |
| A PR introduces a malicious dependency or alternate registry | Cargo.lock | Critical × medium | Fix: `pr-guard` reports changed packages, rejects non-crates.io sources and versions under 14 days old; human review covers package identity and build scripts |
| A PR alters the guard or its workflow | `pull_request` workflow | Critical × medium | Accept: the PR can edit its own workflow; a warning is shown, while the trusted-base checker and maintainer's pre-run review remain the boundary |
| A PR tries to poison the build cache read by `main` | Docker BuildKit | High × medium | In place: PRs and branches read the GHA cache but `docker-local.py` omits `--cache-to` outside `main`, and the `actions/cache` and `rust-cache` steps save only on `main` |
| A stolen maintainer session directly pushes malicious code | Ruleset bypass | Critical × medium | Accept until release; remove the bypass and require signed commits before publishing |

### Hostile node

Class 8 in detail. In place on nodes: replicas at R = 5 points with repair
([replication](../architecture/bootstrap.md#replication-and-repair)), node-ID proof of work,
disjoint lookups and IP-group limits ([routing defences](../architecture/p2p-networking.md)),
local reputation and storage trust, and the profile proof of work. Every record is signed or
encrypted end to end, so a node can withhold or delay data but not forge it. In `rust/client`,
clients score the nodes they use and cross-check their mailbox at a second replica.

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| The accepting node drops an envelope or claims two holders it does not have | `mailbox.put` | High × high | ⚠️ Partial: `Session::receive` answers with a delivery receipt inside MLS, and without it the sender's outbox resends 1 h after acceptance, then up to a day apart, for 30 days; a resend tries another replica key first, and a receipt for a later write lowers the score of the node that accepted the earlier one. Partial: scores live in memory only |
| A node hides part of a mailbox from its owner | `mailbox.fetch` | High × high | In place: transactional `Session::cross_check` unions bounded pages from holders of two distinct replica keys, scores only a complete withholding reply, and keeps ACKs pending until both answer. Desktop and FFI mail passes persist a daily schedule and rerun immediately after an MLS gap; unavailable independent coverage and failed or unresolved work stay due |
| A node refuses one user | put, fetch, get | High × medium | Fix: the client moves to another replica key ([ADR 0009](../decisions/0009-message-delivery-and-storage.md)) |
| A node serves an older signed profile | `profile.get` | High × medium | Fix: the client keeps the newest version seen and asks several replicas ([above](#mitm-and-key-verification)) |
| A search node poisons, reorders or hides results | Search | Medium × high | Fix: the client checks results and asks 2 nodes ([above](#spoofing)) and ranks results itself. Accept: a node still picks which matches it returns |
| An accepting node sets false `source_group` labels to steer tokenless eviction | `replica_put`, repair | Low × medium | Accept: replicas file every label under the acceptor's own `via`, so it can only evict envelopes it handed in ([tokenless pool](../architecture/bootstrap.md#mailbox-envelope)) |
| A node lies in inventory during repair | Node to node | Medium × medium | Accept: every copy is verified on its own, and only holders of a replica key can pull its envelopes |
| A holder shortens the expiry or ages the owner of a copy it repairs | `replica_put`, repair | Low × low | Accept: only copies the receiver lacks, never past its own TTL, and the other replicas keep the right expiry |
| A forged node-ID or profile proof of work | DHT, search | High × medium | Accept: both are checked; such a node is not routed to, such a profile is not indexed |
| False roles or false limits in `info` and status | DHT, `/dyapp/node` | Medium × medium | Accept: the client treats `info` as a hint within compiled floors ([Downgrade](#downgrade)); a role that is not served costs the node reputation |
| Harvesting peer and profile data | DHT, search | Medium × high | Accept: profiles are public by design and Kademlia routing tables are open; metadata is class 4 ([above](#traffic-analysis)) |
| Colluding or Sybil nodes take every replica of a key | DHT | High × medium | Accept: [ADR 0008](../decisions/0008-sybil-and-eclipse-defences.md) makes a targeted eclipse costly, not impossible |
| A holder that is no longer closest keeps its copy unseen | DHT | Medium × medium | Fix: holder-side republish ([network growth](../architecture/bootstrap.md#replication-and-repair)) |
| Sybils near a key receive republished data | DHT, republish | Medium × medium | Accept: republish goes only to trusted peers, the data is encrypted or signed, old holders keep their copies, and the exposure lasts at most one TTL |
| Churn causes republish traffic | DHT, republish | Low × medium | Fix: a key is handed over at most once an hour, 16 at a time, and only while traffic is under 50 % |
| A client keeps using nodes that failed it | Client | Medium × high | In place: `rust/client` `scores` counts refusals, timeouts, invalid data and older profiles per node, halves the penalty daily and tries the lowest penalty first, falling back across replica keys ([replication](../architecture/bootstrap.md#replication-and-repair)); missing receipts count once delivery receipts exist |
| A connected node trickles, or a coordinated swarm earns rank and degrades together | Client selection | High × high | In place: bounded operation budgets, sufficient-node pools, slow-outcome circuits, per-node/group load caps, real-operation-only seeded exploration and rolling-cost challenger replacement ([design](../design/node-selection.md)). Restart does not persist health reputation. A swarm across independent groups and a response that stays below twice the honest challenger cost remain accepted residual risks |

### Denial of service

Class 9 in detail. In place: token buckets per peer ID and IP group with local bans
([rate limiting](../architecture/bootstrap.md#rate-limiting)), disk, traffic, memory, connection
and stream guards, frame size caps and request timeouts
([resource guards](../architecture/bootstrap.md#resource-guards)), and Argon2id checks on their
own two permits with a cache of confirmed proofs ([search](../architecture/bootstrap.md#search)).
Volumetric floods below libp2p stay out of scope ([below](#out-of-scope)).

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| A stranger fills a mailbox to its 10 MiB with junk, so the owner gets `FULL` and no messages | `mailbox.put` | High × high | Fix: write tokens. The owner gives each contact, inside MLS, a write token signed by the mailbox key; envelopes with a token use the 10 MiB, envelopes without one (a first message) go to a small pool per mailbox evicted by peer and source group. The node sees a token pseudonym, not the sender. Implemented: `limits.require_write_tokens` is on by default, client sessions trade tokens after a join, with signed revocation of a blocked contact's token keys ([tokenless pool](../architecture/bootstrap.md#mailbox-envelope)) |
| Fresh keys flood a store with envelopes or profiles, so it evicts the oldest real records | `mailbox.put`, `profile.publish` | High × medium | Fix: the tokenless pool and a store-wide tokenless share (`limits.tokenless_share_pct`, implemented) bound envelopes; store nodes check the profile proof of work as search nodes do |
| A botnet across many IP prefixes and peers fills a mailbox's tokenless pool, so real first messages are evicted | `mailbox.put` | Medium × low | Accept: the pool is best effort; contacts with a write token are not affected, and the sender of a first message retries |
| Many peer IDs from one IP group open thousands of connections; the per-peer limit is 4 | libp2p | Medium × high | Implemented: `max_connections_per_ip_group` (default 32) combines pending and established incoming connections; outgoing exempt. Failure/close frees slots; real TCP tests cover the 33rd refusal and composed guard cleanup ([resource guards](../architecture/bootstrap.md#resource-guards)) |
| An attacker rotates /48 prefixes inside its /32, or IPv4 addresses inside a /16 | All requests | Medium × medium | Implemented: a second, coarse bucket per /16 and /32 with ten times the group budget ([rate limiting](../architecture/bootstrap.md#rate-limiting)). Accept: users behind one CGNAT share a bucket |
| Crafted protobuf, SDP or MLS input panics a decoder or allocates without bound | Every codec | High × medium | Fix: cargo-fuzz targets for every network codec, run in CI |
| Relay traffic through TURN | `node.turn`, coturn | Medium × medium | Fix: the coturn example sets `user-quota`, `total-quota` and `max-bps` |
| Bypass the TURN `user-quota` with fresh peer IDs: the credential username carries a free peer ID | `node.turn`, coturn | Medium × high | Fix: the username carries a keyed pseudonym of the client's IP group instead, so one group shares one quota ([TURN credentials](../architecture/bootstrap.md#turn-credentials)); `total-quota` and `max-bps` bound the relay as a whole |
| Slow SQLite calls stall the swarm loop, so cheap requests starve every peer | Store requests | Medium × medium | Implemented: store requests run on blocking workers off the swarm loop, after the rate limits ([served protocol](../architecture/bootstrap.md#served-protocol)) |
| Expensive search queries, fake profile floods, signal spam, catch-up traffic, messages to non-matches | Search, mailbox | Medium × high | Implemented for search queries: a fair queue per IP group and a load-driven hash puzzle ([search](../architecture/bootstrap.md#search)). Implemented against fake profiles: canonical places, a newcomer quota, eviction by place and heartbeat proof of work; accepted residual risks in [search capacity](../architecture/search-capacity.md#adversary). Implemented against signal spam: signals have their own per-mailbox quota with the oldest evicted, so they never block messages ([limits](../architecture/bootstrap.md#limits-and-abuse)). Catch-up traffic and the non-match limit are planned separately |
| Fakes remain alive through the 30-day newcomer window | Search publication and heartbeat | Medium × high | Accept: paying daily proof of work makes them established; the newcomer quota no longer bounds their total share. Largest-place eviction still applies ([capacity model](../architecture/search-capacity.md#adversary)) |
| Fakes claim a real rare place | Search publication | Medium × high | Accept: canonical IDs prevent invented places, not a false claim about a real one; water-filling cannot distinguish genuine residents from fakes |
| Honest newcomers compete with fresh fakes | Search publication | Medium × high | Accept: both share the 10 % record-byte quota and oldest-heartbeat eviction. Size eviction targets established keys only, so it does not repeatedly halve the newcomer pool; quota pressure and TTL can still remove honest newcomers before 30 days ([search](../architecture/bootstrap.md#search)) |
| A malicious peer seeds fakes during a new node\'s first 30 days | Inventory catch-up | Medium × medium | Accept: catch-up keys enter as established during this grace window to let a new node bootstrap; the newcomer quota cannot protect this path |
| GPU or many IP groups solve the load puzzle cheaply | Search query/get | Medium × high | Accept: the fixed 12-bit puzzle is not a throughput bound on fast hardware; 64 newcomer slots and every-fourth service preserve a retryable newcomer lane, while valid-work weights 1–4 bound each established peer and IP-group share. A distributed attacker can still acquire many shares and cause `RATE_LIMITED` ([capacity model](../architecture/search-capacity.md#adversary)) |
| A coordinated agent swarm stockpiles established identities and floods search queries | Search query/get | High × high | Implemented: fixed 12-bit puzzle, 25% newcomer reservation (64 slots), 192 established slots and monotonic valid-work weights 1–4 with one-day decay ([ADR 0041 executable evidence](../decisions/0041-adaptive-swarm-defence.md#executable-evidence)). Accept: stockpiled/aged identities, distributed solving and dishonest valid-looking history remain possible; overload can still delay or reject honest work with `RATE_LIMITED`. No uniqueness, availability or permanent-global-optimum claim |
| A flood of profile changes during a search index rebuild keeps it from settling | Search publication and heartbeat | Low × medium | Accept: after three postpones or overflows in a row the node stops writes for one full replay under the writer lock (at most 262 144 tracked keys) and logs `stop_the_world` ([rebuild](../architecture/bootstrap.md#storage-on-a-node)) |
| Filling the disk during a search index rebuild | Any write | Low × low | Accept: after three free-space aborts in a row the node drops the index and refills it by catch-up, answering `partial` meanwhile, and logs `drop_refill`; clients ask other search nodes |
| Signature and Argon2id checks used to burn CPU | Writes, search | Low × medium | Accept: Ed25519 is cheap and runs after the buckets; Argon2id has its own permits and a cache |
| Slow or idle streams hold connections | libp2p | Low × medium | Accept: requests time out after 20 s, idle connections after 60 s. Direct and relay setup are bounded to 10 s by the final transport builder and free admission. Client discovery/failover chains have a 30-second total budget |

### Desktop webview commands

The three desktop builds generate one local capability for the `main` webview. The capability
grants only the application commands listed in `clients/desktop/ipc_acl_build.rs`. Registering
a command in the Rust dispatcher does not grant it to a webview. Remote origins and other
webview labels have no capability. Native smoke builds allow their fixture commands explicitly
and verify that a registered command outside the list is refused. The shipped clients disable
the `window.__TAURI__` API. Importing the bundled core module or adding a replacement global
still leaves command admission with Tauri's native capability. Every shipped window disables
devtools, and `freezePrototype` prevents injected code from replacing JavaScript built-ins.
A repository regression rejects HTML-parsing sinks in shipped UI JavaScript; fixture-only scripts
are outside the shipped frontend directory.

### Input inventory

`untrusted-inputs.csv` maps each scanned protobuf, image, QR, archive, P2P event, Tauri and
UniFFI byte/string entry point to a guard. `tests/scripts/check-untrusted-inputs.py` runs in quality,
uses `rust-functions` identities instead of line numbers, and rejects missing or stale rows and
missing fuzz targets, tests, limit constants or allow-list symbols. Add or update the row in the same
commit as the input or guard. Separate multiple same-kind guard references with semicolons.

`allow-list` records an explicitly reviewed boundary, not proof of runtime validation. Prefer a fuzz
target or behavioral test for a new parser. The scanner recognizes the documented decoder families;
it is not a semantic data-flow analysis of every possible Rust input.

Android update notification taps target a non-exported activity through an immutable
`PendingIntent`. The activity accepts only canonical stable release pages in the project's
GitHub repository and opens an accepted page in the browser.

The desktop privacy guide command accepts only `en` or `ru` and resolves the language
to one of two fixed project URLs before invoking the browser. The bilingual native smoke
checks both destinations and rejects an arbitrary URL supplied as the language.
Desktop update commands accept only documented interval/trigger values and an exact semantic
version for dismissal. Release opening derives its URL from the validated core offer; the
UI-smoke-only offer fixture uses the same snapshot admission and cannot supply an arbitrary URL.
The macOS tray decodes only the packaged JSON-encoded monochrome template PNG into owned RGBA; Linux and
Windows continue to use the executable icon. The native AppKit smoke renders that image under
light and dark appearances.

Desktop network commands cap a webview-requested wait at 15 seconds, the longest wait the UI
requests. This bounds how long a single connection attempt or network check can wait for a reply.
The shared per-identity network settings apply the same 64 KiB limit when reading and saving.
An oversized draft is rejected before it can replace the last saved settings.
Desktop contact-name lookups process at most 256 Peer IDs per native request. The WebView reads
larger collections in batches and stops applying results when the active identity changes.
Desktop link review rejects a choice list longer than the editable field inventory before
converting choices or opening a connection for confirmation. Its device revocation command
requires an exact 32-byte device key during argument deserialization, before opening the store
or connecting to a node.
The inventory checker tracks callers of the bounded desktop shell settings reader. Node, window
and tray JSON each have a 64 KiB read limit before decoding. The reader checks the path's target
and the opened file for regular-file type. The embedded node converts its
search disk quota from MiB to bytes with saturation at the largest representable value.
The file-backed identity-key loader
accepts exactly 32 bytes from a regular file and requires private permissions on Unix.
The desktop profile, chat and safety QR pickers check encoded PNG/JPEG frame dimensions in Rust
before creating a WebView bitmap. Profile and chat photo commands check the raw RGBA length and
purpose-specific dimensions before
copying the IPC body for background preparation. The shared encoder applies the same checks.
Received profile JPEGs limit both source dimensions to 65,528 pixels so the decoder's scan
coordinates fit its 16-bit arithmetic.
The tray settings command takes two Boolean preferences and four localized labels. It rejects
any label over 256 UTF-8 bytes before changing preferences or updating native menu and notice state.
The desktop safety-number copy resolves its Peer ID through the shared parser. Clipboard clearing
accepts only the 71-byte grouped ASCII representation and compares it with the current clipboard
before clearing. A native unit test checks refusal of malformed input before the clipboard call.

#### Android platform boundaries

- The exported `MainActivity` declares only the launcher filter. Startup follows saved identity
  and app-lock state. The activity does not dispatch incoming URI, action or extra payloads to
  application operations. `LauncherIntentTests` verifies package resolution for the launcher and
  refusal of implicit profile URI and text-sharing intents. `MailJob` is non-exported and requires
  the system job binding permission.
- Full-access link approval, device revocation and identity withdrawal/removal require fresh
  device-owner authentication at the commit boundary. Offline Retry and Remove anyway each prompt
  again; cancellation or an unavailable credential performs no native commit and leaves the action
  recoverable. Each Compose owner retires its callback on disposal, and link/revocation sessions
  revalidate the expected target after authentication.
- Photo picker streams enter `PhotoPrep.readPicked` through the core byte limit. Android
  `ImageDecoder` applies the Rust MIME, dimensions and target-size plan before decoding pixels.
  Sticker picker streams enter `SavedStickerPicker.archiveReader` and the bounded core TAR import.
  The shared photo/preview and sticker TAR fuzz targets exercise the core decoders. Native
  `PickedInputTests` checks the exact byte boundary and early provider failures, and
  `PhotoPrepTests` exercises the native image adapter. `SavedStickerPresentationTests`
  verifies that a provider result from a closed opening cannot reach archive import.
- Incoming chat text uses the shared `chat_text` projection before Compose rendering. The Android
  emulator fixture supplies a Unicode message and a protocol-limit word over the real mailbox.
  Compose uses paragraph line breaking for message bodies. The geometry test checks wrapping,
  row bounds and the expected visible text. Composer input retains the last valid
  draft when an edit exceeds the shared UTF-8 limit. Both the active draft and the draft held while
  editing are validated during Android saved-state serialization and restoration.
  `ChatDraftBoundsTests` checks oversized input and the last valid draft through the
  production saved-state adapter.
- Android appearance preferences accept packaged language tags and known theme values. A saved
  value of an unexpected type falls back to the system appearance or language.
  `AppearancePreferenceTests` exercises both wrong-type reads against Android preferences.
  A wrong-type local-network prompt marker is treated as absent. The platform permission check
  still controls access, and the next automatic prompt attempt records a boolean marker.

#### iOS photo provider boundary

The shared iOS photo picker reads the provider's temporary file during the callback, with the
core byte limit applied before the image reaches profile, chat or QR decoding. The native
`PhotoPrepTests` cover exact-limit, oversized and missing files. The iOS profile editor bounds
both current and legacy local JSON drafts to 64 KiB before decoding or migration. A refused
legacy draft stays in place and is never copied into the active slot.

- Contact and device-link QR images go through bounded image preparation and exactly-one-payload
  checks. Native tests cover malformed, wrong-owner, reversed and duplicate codes; the real contact
  sheet also covers confirmed sensitive copying and denied camera access. Camera callbacks and
  invitation completion check the current identity and opening.
- Full-access link approval, device revocation and identity withdrawal/removal require fresh
  LocalAuthentication device-owner success before the native commit. Link and removal retain their
  opening/context checks; revocation also rechecks the exact key after the callback. Refusal makes
  no commit, and Retry or Remove anyway requests new authentication.
- Pasted or scanned device-link text is parsed before approval; the native UI journey rejects an
  altered invitation before confirmation. The two-registry native fixture exercises transfer,
  verified device lists, revocation and Keychain erasure. No peer-provided link becomes an arbitrary
  URL or application command.
- Peer text and profile fields use the common text/profile validation before presentation. Identity,
  network and legacy startup files are opened only for their selected slot; malformed or unavailable
  content stays in recovery and never creates a replacement identity. The common machine-checked
  inventory covers the exported UniFFI byte/string calls, with native owner-switch regressions.

### Homoglyphs and Unicode tricks

Class 10 in detail. In place: rustc refuses bidi control characters in Rust code, and
`clippy -D warnings` turns `confusable_idents` and `mixed_script_confusables` into errors.
`check-repository.py` refuses format and private-use characters in every tracked file, non-ASCII
paths and non-ASCII Swift and Kotlin sources
([code quality](../development/code-quality.md#hidden-unicode)). Lookalike names in profiles are
class 5 ([above](#spoofing)).

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| Trojan Source: bidi overrides or invisible characters in Dart, Kotlin, Swift, Python, shell, YAML or docs | Pull requests, dependencies | High × medium | In place: `make quality` and CI refuse Unicode format (bidi, zero-width) and private-use characters in every tracked text file |
| Confusable identifiers in Rust | Pull requests | High × low | Accept: refused by the Rust lints above |
| Confusable identifiers in other languages | Pull requests | Medium × low | In place: the same check keeps Swift and Kotlin sources ASCII only; there are no Dart sources yet. Accept: Cyrillic and emoji stay allowed in strings and docs |
| Lookalike file names and paths (Cyrillic letters, invisible characters) | Pull requests | Medium × medium | In place: the same check refuses non-ASCII paths |
| Typosquatted crates, pub or Gradle packages | Dependencies | High × medium | Out of scope here: class 2 ([above](#supply-chain)) |
| A lookalike commit author | Git history | Medium × low | Fix: signed commits on a protected `main` ([above](#ai-agents-and-developer-tooling)) |
| A lookalike repository, organisation, domain or store listing ships a fake app | GitHub, DNS, app stores | High × medium | Fix: one page lists the official names (repository, application ID, signing key fingerprints, domain); before the first public release the domain, its obvious lookalikes, the store IDs and the crate and pub names are reserved; releases are signed (class 2) |
| Lookalike links in docs and issues | Markdown | Low × low | Accept: the format-character check and review |

### Social engineering and operations

Class 11 in detail. In place: a seed may be pinned to its peer ID and the client's built-in list
always is, and that list stays empty until independent operators run public seeds
([ADR 0008](../decisions/0008-sybil-and-eclipse-defences.md)); an operator's deny list refuses
users on that node only, and lists received from other nodes are stored, never applied. The
[security policy](../../.github/SECURITY.md) and GitHub private vulnerability reporting are enabled.

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| Phishing or takeover of a maintainer account (GitHub, crates.io, pub, app stores, domain registrar) | Email, fake login pages, SIM swap, account recovery | High × medium | Fix: hardware-key 2FA on every account, recovery codes kept offline, tokens scoped and with an expiry; signed commits on a protected `main` ([above](#ai-agents-and-developer-tooling)) |
| A fake release or a fake download page | GitHub, lookalike domains, stores | High × medium | Fix: signed builds for every platform (class 2) and the official names page with key fingerprints ([above](#homoglyphs-and-unicode-tricks)) |
| A fake "official" seed or node list | Websites, chats | Medium × medium | Accept: seeds are pinned to peer IDs and the built-in list is empty; once public seeds exist, the official names page lists them |
| Fake support channels ask users for keys or codes | Social networks, chats | Medium × medium | Fix: the official names page lists the support channels and says that the project never asks for keys, codes or backups |
| Forged abuse reports push an operator to deny-list a user | Email to operators | Medium × medium | Accept: one node's refusal; the user goes to other nodes. In place: the [operator page](../operations/abuse-and-legal-requests.md#checking-a-report-before-acting) tells operators to check a report before acting and never to apply received lists unread |
| One operator's deny list censors users on other nodes | Deny-list exchange | Medium × medium | Accept: each operator denies on their own node only ([access control](../manuals/bootstrap.md#deny-list)); exchange is off in the first release and received lists are never applied automatically ([exchange](../architecture/bootstrap.md#deny-list-exchange)) |
| A user wrongly denied has no one to appeal to | Operators | Medium × medium | Accept: abuse response is technical only, see [below](#illegal-content-and-legal-pressure) |
| Someone posing as a maintainer asks an operator for node keys or logs | Email, chats | High × low | In place: the [security policy](../../.github/SECURITY.md) says maintainers never ask for keys or logs; the [deployment guide](../operations/deployment.md) links it |
| A vulnerability is published before a fix | Public issues | High × medium | In place: [security policy](../../.github/SECURITY.md) with GitHub private vulnerability reporting |
| A scammer in a chat asks for a code or sends a lookalike link | Messages | Medium × medium | Fix: messages from people who are not contacts are marked and land in a separate requests list; links show their full host, IDN hosts in punycode. Verification of contacts is class 5 ([above](#spoofing)) |
| Signing keys, the domain and the accounts are held by one person | Maintainer loss | Medium × low | Accept: the code is open and can be forked; a fork gets new names and keys |

### Client-side exposure

Class 16 in detail. In place: app data is excluded from OS backups and device transfer, and the
Android app exports only its launcher activity (the manifest is checked in CI). Mobile keys are
wrapped by the platform keystore, device-only and outside OS backups
([encryption](encryption.md)); the file-backed desktop identity key is raw in its slot and may be
copied manually by the user. That copy can be stolen or reused, so the user must protect it.
Owned Rust secrets use zeroizing wrappers, but owned buffers and managed-language copies crossing
FFI are freed, not guaranteed wiped; this platform-boundary residual is accepted for v0.0.1 and
its callback-upgrade trigger stays explicit at the two wrap call sites.
The local database and MLS state rely on platform data protection.
A compromised OS, root and accessibility malware are out of scope.

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| Android auto-backup or iCloud copies the database and MLS state to the cloud | OS backups | High × high | In place: `allowBackup="false"` and data extraction rules that exclude everything from cloud backup and device transfer; iOS and macOS mark the app folder as excluded from backup; keys are device-only |
| Lock-screen notifications show the sender and the text | Notifications | Medium × high | Fix: by default a notification says only "New message"; a setting shows the name or the text. Android private visibility, iOS hidden previews |
| Screenshots or the recent-apps thumbnail show chats | OS screenshots, app switcher | Medium × medium | Fix: the app-switcher thumbnail is always blurred; a setting, off by default, blocks screenshots (`FLAG_SECURE`) |
| Other apps read copied keys or safety numbers | Clipboard | Medium × low | Fix: keys and safety numbers are copied marked as sensitive and cleared after 60 seconds. Accept: ordinary copied text |
| Logs or crash reports carry content, keys or contacts | Logs, crash reporters | High × medium | Fix: client logs never carry message content, keys or contacts' identifiers; release builds log warnings and errors only; no third-party crash reporting |
| The local database is read from a device without disk encryption | Desktop files | High × low | Accept: platform data protection on phones, disk encryption on desktops; flash may keep deleted data |
| Another app with ordinary permissions reads app files or calls its components | Android, desktop | High × low | In place: no exported component but the launcher activity (checked in CI); files readable by other apps are impossible from API 24 and the app needs API 31. Accept on desktop: other processes of the same user, keys stay in Secret Service or DPAPI |
| A lost or sold device keeps access to the account | Device loss | High × medium | Fix: another device of the owner revokes it: it leaves the signed device list, contacts remove it from MLS groups (`Group::remove_revoked`) and an identity-signed `revoke` closes its mailbox on the nodes (`publish::revoke_device`). The device detects the revocation, and refuses to list itself again, with `Session::own_device_revoked` and the Linux client wipes the identity once a node refuses its mailbox and the newest profile drops it (node, `rust/client` and the Linux screens and wipe implemented; the Android screens and wipe are planned). Accept: history stored on a stolen unlocked device; the planned app-wide [mobile app lock](../design/v0.0.1-client-screens.md#mobile-app-lock) narrows casual access but does not encrypt local files or defend against a compromised OS |
| A compromised OS reads everything | Root, malware | High × low | Out of scope |

The stored-data minimisation audit additionally distinguishes accepted exposure from actionable
retention. Accepted: public profiles and protocol metadata, anti-rollback tombstones/replay marks,
plain client SQLite under platform protection, optional OS notification content, operator-authored
deny entries and physical-flash remnants. Follow-ups cover stale peer/anchor cache clearing,
received-deny retention, sticker-sharing proof after Clear chat and legacy-root cleanup; existing
work covers Android legacy root and iOS media-cache controls. No anonymity or guaranteed-erasure
claim follows from those bounded caches.

### Node internals disclosure

Class 13 in detail. In place: `NodeInfo` carries roles, limits and retention but no software
version; nodes have no HTTP admin endpoint, and the opt-in metrics listener binds loopback only,
serves only `GET /metrics` and labels series from fixed tables ([metrics
listener](../architecture/bootstrap.md#metrics-listener)); `node status` and `node state` log lines
carry no peer or key identifiers and request logs are not written; `dyappd status` is a local
command. Identify sends the agent version `dyapp` and only the global listen addresses, or all of
them when none is global (a LAN or test network), so a node listening on `[::]` or `0.0.0.0`
keeps its LAN, Docker and VPN addresses.

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| Learn a node's private LAN, Docker or VPN addresses | Identify listen addresses | Medium × high | Fix, implemented: a node announces only global addresses unless all its listen addresses are non-global (a LAN or test network); receivers drop non-global addresses learned from identify of a peer with a global address |
| Pick an exploit by the libp2p version | Identify agent version | Medium × medium | Fix, implemented: the agent version is the constant `dyapp`, no version. Accept: protocol versions stay visible, they are needed to talk |
| Learn a node's roles from its protocol list and `NodeInfo` | Identify protocols, `node.info` | Low × high | Accept: clients need roles and limits to choose nodes |
| Map the network from Kademlia replies | `FIND_NODE` | Low × high | Accept: routing needs it; Sybil limits are in [Hostile node](#hostile-node) |
| Probe internals through error replies | Request errors | Low × medium | Accept: replies carry status codes only, no paths or internal messages |
| Read logs or status output | Node host | Medium × low | Accept: local to the operator; logs carry no peer or key identifiers. Malformed TOML and config type diagnostics avoid echoing source values that may contain secrets |
| Scrape the metrics endpoint | Metrics | Medium × medium | Fix: implemented; the listener is off by default, binds only `[::1]` and `127.0.0.1`, has no authentication beyond that, bounds connections, head size and time, and carries no peer or key identifiers ([metrics listener](../architecture/bootstrap.md#metrics-listener)). Accept: any local user of the host can read the counters |
| An attack or a failing node goes unnoticed | Operator | Medium × high | Fix: Prometheus metrics on an opt-in loopback listener ([metrics](../architecture/bootstrap.md#metric-families)); alerts are the operator's scraper's job ([monitoring](../manuals/bootstrap.md#status-and-metrics)) |
| Fingerprint a node by response timing | Any request | Low × low | See [Side channels and timing](#side-channels-and-timing) |

### Side channels and timing

Class 21 in detail. In place: nodes compare no secrets. A mailbox nonce is public to the
connection that asked for it, single-use, and checked after the signature; a media release
secret is hashed and looked up by the hash; TURN passwords are checked by coturn. Signature, PoW
and MLS operations come from libraries that keep secret-dependent work constant-time. Message
sizes are covered in [Traffic analysis](#traffic-analysis).

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| Recover a secret from comparison timing | Rust and Dart code | High × low | Fix: secrets are compared in constant time ([code quality](../development/code-quality.md#conventions-not-enforced-by-tooling)); no node code compares one today |
| Guess a mailbox nonce from `==` timing | `mailbox` fetch and ack | Low × low | Accept: the nonce is not secret, is single-use and bound to the connection |
| Time signature or PoW checks | Any signed request | Low × low | Accept: the inputs are public; the PoW cache only tells that a public profile was checked recently |
| Learn whether a profile or blob exists from NOT_FOUND | `profile.get`, `media.get` | Low × high | Accept: profiles are public; attachment blobs are addressed by the hash of their ciphertext |
| Learn whether someone's mailbox holds mail | `mailbox` fetch | Medium × low | Accept: a fetch needs the owner's signature; anyone else gets DENIED |
| Tell when a user is online from response delays | Mailbox, presence | Medium × low | Accept: presence goes only to allowed peers; the replica holding the connection is a residual in [Traffic analysis](#traffic-analysis) |
| See a neighbour's activity behind the same NAT from THROTTLED answers | IP-group quotas | Low × low | Accept |
| Read activity from a phone's power use or network pattern | OS, carrier | Low × low | Out of scope: a compromised OS; the network observer is in [Traffic analysis](#traffic-analysis) |

### Illegal content and legal pressure

Class 14 in detail. In place: a per-node deny list of peer IDs, IP groups, key hashes and blob
hashes; received lists are only stored and applied by hand; envelopes are to be end-to-end
encrypted, so an operator can act on a named hash or key, never on content it cannot read.
Nothing scans content.

Abuse response is technical only: the deny list, local purge of listed blobs, rate limits
and the operator runbooks ([access control](../manuals/bootstrap.md#deny-list),
[abuse reports and legal requests](../operations/abuse-and-legal-requests.md)). The
project has no legal procedure, no abuse desk and no appeal, for its own nodes or for third-party
operators; each operator answers for their own node. The maintainer accepted this residual risk
for the first release: a wrongly denied user moves to other nodes, and a complaint the operator
cannot verify technically has no channel in the project ([out of scope](#out-of-scope)).

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| Illegal media put on a chosen node to expose its operator (a blob is ground until its hash lands there) | `/dyapp/media` `put`, `shard_put` | High × medium | Fix: listing a blob hash deletes the stored copy, its manifest and its shards at once, refuses `shard_put`, `shard_get` and replica puts of it, and repair never restores it. Accept: the node holds it until the operator lists it |
| Replication spreads a listed blob to honest nodes | Replica puts, repair | Medium × medium | Fix: the same purge on each node that lists it. Accept: each operator lists it on their own; received lists stay manual, so one node cannot censor through another |
| Illegal photo in a public profile | Profile media | High × medium | Accept: the operator lists the blob hash or the owner's key |
| A lawful-access or takedown request asks what the node holds | Operator | High × medium | In place: the [operator page](../operations/abuse-and-legal-requests.md) says what the node stores and for how long, what it never has (IP logs, readable envelopes), how to take a blob or a key down and how to answer a request |
| False copyright or abuse complaints used to censor a user | Operator | Medium × medium | Accept: one node's list removes no one; the client moves to another replica after `REFUSED` |
| Content scanning demanded on the client or the node | Law, operator | High × low | Out of scope: it breaks end-to-end encryption; an operator acts on a named hash or key only |
| Seeds and nodes in one jurisdiction, all pressured at once | Seeds, hosting | High × medium | Accept: the network starts with two seeds and a node's location cannot be checked, so there is no jurisdiction rule; spreading seeds over distant address ranges is a recommendation, not a guarantee |

### Data tampering

Class 15 in detail. In place: every signed record is verified with `verify_strict` over the bytes as
received, under a versioned domain label, and unknown fields stay inside the signed bytes; media
is addressed by its SHA-256 and a rebuilt shard must match it; the highest profile version wins,
a signed tombstone blocks older versions, and the keep list is versioned.

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| A node swaps a media blob or a shard | Media fetch, shard rebuild | High × medium | Accept: the key is the SHA-256 of the blob and a rebuilt shard is checked against it; media is encrypted with a key sent inside MLS (planned) |
| A node re-encodes a record, adds or drops fields, or mauls the signature | Any `SignedRecord` | High × low | Accept: the signature covers the bytes as received, never a re-encoding; unknown fields are kept; `verify_strict` |
| Rust and the app languages parse the same signed bytes differently | FFI | High × low | Accept: signed records are parsed and verified only in Rust; Kotlin and Swift get checked records, never Protobuf ([FFI rules](../architecture/ffi-design.md#design-rules-target)) |
| A node serves an older, validly signed profile of a contact (rollback or freeze) | `profile.get` | High × medium | Fix: the client keeps the highest version it has seen per contact and refuses lower ones; it asks two holders with different replica keys and takes the higher version |
| A rolled-back device list or a stale KeyPackage | KeyPackage fetch | Critical × medium | The node checks its current profile and expiry; `rust/client` keeps the highest version seen (`profiles::Profiles`) and verifies the full MLS signature, certified leaf key and lifetime (`Device::create_group`). See [MITM and key verification](#mitm-and-key-verification) |
| An old keep list or a tombstone replayed | `media.keep`, `profile.publish` | Medium × low | Accept: the keep list is versioned and cannot restore a removed hash; a tombstone blocks older versions |
| A node strips or forges the verified mark of a contact | Contact list | High × low | Accept: verification is stored only on the client and bound to the identity key; nodes never see it |
| A forged or poisoned shared deny list | Deny-list exchange | Medium × low | Accept: the exchange is not part of the first release (both switches off); lists are signed with the node key under their own label; received lists are only stored, an operator applies them by hand |

### Replay

Class 19 in detail. In place: `fetch` and `ack` carry a single-use nonce bound to the connection;
every other request is idempotent ([bootstrap](../architecture/bootstrap.md#served-protocol)).
Profiles and keep lists are versioned, and signed times must be within 10 minutes of the node's
clock to refresh liveness, so a replay extends nothing. Signature domains keep one kind of
record from being replayed as another ([Cryptography](#cryptography)).

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| Replay a captured `fetch` or `ack` | `mailbox` | High × low | Accept: the nonce is single-use and bound to the connection |
| Replay a `replica_ack` | Node to node | Low × low | Accept: it deletes only ids the device already acked |
| Replay a `revoke` or `replica_revoke` | `mailbox`, node to node | Low × low | Accept: it only revokes the same keys again, until the same expiry |
| A node links a mailbox's blocked contacts by their revoked token keys | `mailbox.revoke` | Low × medium | Accept: it sees token pseudonyms for up to 31 days + one TTL, not identities; at most 4096 keys per mailbox, so revokes cannot grow its storage without bound |
| Close someone else's device mailbox with a `revoke` carrying a self-made device certificate | `mailbox.revoke` | Medium × low | Fix: a close needs the `owner` binding the device signed at linking with its own key, naming the identity that signs the revoke; a certificate alone is not accepted |
| Replay an acked envelope, or repair it back from a replica that missed the ack | `mailbox.put`, repair | Low × medium | Accept: the device drops duplicates by message id and MLS refuses a reused key generation; the copy costs the sender's quota until the TTL |
| Replay an old profile, heartbeat or keep list | `profile.publish`, `search.heartbeat`, `media.keep` | Medium × low | Accept: the version and the 10-minute window; a replay never refreshes liveness |
| Bring back a released attachment by replaying its signed `attach` | `media.attach`, media replica put, repair | Medium × medium | Fix: a node keeps the release hash of a released attachment until the attachment's expiry and refuses an `attach`, replica put or repair with it. Accept: a holder that missed the `release` keeps the attachment until its expiry |
| Replay a `release` | `media.release` | Low × low | Accept: idempotent; only the sender and the recipient know the secret |
| Send a record signed for one node to another | `keep`, `attach`, `publish` | Low × high | Accept: these records are meant for every holder; `fetch` and `ack` are bound to the connection |
| Replay a record from a test network on the main one | Any signed record | Low × low | Accept: it only publishes the owner's own data |
| Reuse TURN credentials | `node.turn` | Low × medium | Accept: the username carries an expiry |
| Replay an MLS message or an old commit | Client | High × low | Accept: OpenMLS deletes used keys and refuses old epochs |
| Feed an old deny list | Manual import | Low × low | Accept: received lists are applied by hand |

### Injection

Class 18 in detail. SQL binds runtime values. Store identifiers and clauses come from fixed
statements, typed selectors, or reviewed in-code constants. The quality gate checks formatted SQL
templates and the Rust CodeQL job checks data flow into rusqlite. Media files are named by the hex
hash of their content. The node runs no commands and logs no peer-supplied text.
[SQL rules and checks](../development/code-quality.md#sql).

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| SQL injection through profile fields, search filters or keys | `search`, `profile`, `media` | High × low | Accept: bound parameters only; no `LIKE` or full-text patterns are built from input |
| Path traversal through a blob name | `media.put`, `shard_put` | High × low | Accept: file paths are the hex hash split into two directory levels; temporary files use a UUID |
| Path tricks in config | `dyappd` config | Low × low | Accept: paths are set by the operator, who already controls the host |
| Log injection: newlines or ANSI escapes in logged values | `tracing` | Low × low | Accept: logs carry peer ids, addresses and error kinds, not peer text; `tracing-subscriber` escapes ANSI sequences in fields |
| Command injection | Packaging scripts, systemd unit, Makefile | High × low | Accept: no node code runs a command and the scripts take no network input |
| Markup, links or URL schemes in profile text | Apps | High × low | Accept: apps show peer data as plain text, with no markdown, HTML or autolinks, the desktop webview only as text nodes ([Attacks on the client](#attacks-on-the-client)), and register no URL schemes ([code quality](../development/code-quality.md)) |
| A malicious preview or profile thumbnail exploits or crashes the image decoder | Chat previews, `Photo.thumbnail` | High × medium | Fix (core done, Android calls it through UniFFI): `check_preview` refuses over 24 KiB, a non-JPEG or a frame header over 320 × 320 before decoding, caps decoded JPEG bytes at 1 MiB, accepts RGB and grayscale pixels, and turns a decoder panic into an error (`rust/ffi`, `preview.rs`); the crash found in `zune-jpeg` AVX2 is retained in the fuzz corpus |
| Bidi overrides, zero-width or oversized strings in profile fields | `profile.publish`, `search.publish` | Medium × medium | In place: every profile string has a character limit and the text rule in [Spoofing](#spoofing); `interests` has a count limit |

### Downgrade

Class 20 in detail. In place: nothing is negotiated. Both transports are strong (QUIC with
TLS 1.3, TCP with Noise only), protocol IDs carry no version and protobuf evolves additively, MLS
accepts only ciphersuite 0x0001 ([Cryptography](#cryptography)), and the Argon2id parameters of
the proof of work are fixed in code.

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| Block UDP to force TCP instead of QUIC | Network | Low × medium | Accept: Noise over TCP is as strong as TLS 1.3 over QUIC |
| Strip the security upgrade or offer a weaker one | multistream-select on TCP | High × low | Accept: Noise is the only upgrade offered and accepted; a plaintext or second security upgrade is never added |
| Force an old protocol version | Protocol IDs | High × low | Accept: there are no versions; a node enforces every rule whatever the client sends ([node protocol rationale](../architecture/p2p-networking.md#why-the-node-protocol-uses-libp2p)) |
| Weak MLS ciphersuite | KeyPackages, Welcomes | Critical × low | Accept: only 0x0001 ([Cryptography](#cryptography)) |
| A hostile node lies in `NodeInfo` to downgrade clients: a tiny size limit, a huge proof-of-work minimum, a weaker requirement | `node.info`, replies | Medium × medium | Implemented: `NodeInfo` values are hints only; a client keeps compiled floors, only tightens its requests and skips a node whose values fall outside the accepted range (`dyapp_p2p_net::hints`, [protocol evolution](../architecture/protobuf-schema.md#evolution-rules-proto3)) |
| A node announces weak Argon2id parameters | Proof of work | High × low | Accept: the parameters are constants, not announced |
| An operator lowers `search.min_profile_pow_bits` or other limits | `dyappd` config | Low × medium | Accept: it weakens only that node; every other node checks gossip against its own minimum, and config validation bounds each value |

### Reflection through an honest node

Class 17 in detail: an attacker makes honest nodes send traffic to a victim it names. Every
node-to-node surface either checks the address it is told to dial or answers only over the
requester's own connection.

| Surface | Defence | Status |
|---------|---------|--------|
| identify `listen_addrs` handed out by both DHTs | An address on the connection's own IP is routed at once; any other one only after a peer-ID-pinned dial reaches that peer, at most 4 pending per peer and 64 per node, each tried once an hour ([protocol](../architecture/bootstrap.md#protocol)) | ✅ Implemented |
| Kademlia `ADD_PROVIDER` addresses | A remote provider is stored only for the search and TURN keys, from a peer ID with the node-ID proof of work, and only when each of its addresses has the IP of a live connection from it; search Kademlia stores no remote providers ([protocol](../architecture/bootstrap.md#protocol)) | ✅ Implemented |
| Kademlia `closer_peers` naming fake peers at a victim's address | Dial guard: no dial to a peer ID without the node-ID proof of work, at most 4 dials in flight and 10 failed dials a minute per /24 or /48, no internal ranges ([dial filtering](../architecture/p2p-networking.md#dial-filtering)) | ✅ Implemented |
| TURN relay to the operator's network or cloud metadata | The coturn example denies internal ranges, multicast and TCP relay ([TURN relay](../manuals/bootstrap.md#turn-relay)) | ✅ Implemented for internal targets |
| Replication fan-out of clients' puts ground onto one node, so it bans an honest sender | `replica_put` only from node-ID proof-of-work peers; at most 50 units/s per destination; a rate refusal of a node's `replica_put` is no strike ([replication](../architecture/bootstrap.md#replication-and-repair), [limits](../architecture/bootstrap.md#limits-and-abuse)) | ✅ Implemented |
| autonat dial-back | Accept: the server dials the observed IP, global addresses only, throttled; the attacker picks only the port | Accepted |
| Search replies, mailbox push, media and mailbox repair, gossipsub | Accept: replies go over the requester's authenticated connection, a search reply is at most 1 MiB, repair answers only the closest or trusted peers, gossipsub runs in strict mode without peer exchange | Accepted |

Accepted residuals:

- Peers behind one CGNAT or NAT IP can claim each other's ports.
- The TURN relay still reaches public addresses, bounded by `user-quota`, `total-quota` and
  `max-bps`.
- A proof-of-work flooder is no longer banned for `replica_put` overload and can crowd honest
  replicas out of a sender's per-destination cap until repair; the peer and IP-group buckets
  still refuse it.
- A claimed public address is still dialled, at up to 10 failed dials a minute per /24 or /48
  per node: each reflected dial costs the attacker a node ID's proof of work.

### Clock manipulation

Class 22 in detail. In place: signed heartbeat and direct keep times must be within 10 minutes of the
node's clock, an attachment's `created` at most 10 minutes ahead, and a replayed record never
extends retention ([Replay](#replay)). Retention and expiry run on the node's clock.
Nodes report `server_time` in `info` and signed-time `INVALID` replies. Startup seed checks and
signed-time failures refresh a process-local, lower-median offset from at least three distinct nodes;
heartbeat, keep, media state and attach signing use it ([clock hints](../architecture/protobuf-schema.md#clock-hints)).
Monotonic timers and retry schedules stay on local clocks, and no consensus or persisted offset is
claimed. Before a median exists, a signed-time `INVALID` with a nonzero hint tells the user to check
the device clock; legacy zero hints and other failures keep their generic error semantics.

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| Future-dated heartbeat, keep or attach to live longer | `profile.heartbeat`, `search.heartbeat`, `media.keep`, `media.attach` | Medium × low | Accept: the 10-minute window bounds the gain to 10 minutes |
| Backdated record | Same | Low × low | Accept: a heartbeat or keep outside the window is `INVALID`; a backdated attach only expires sooner |
| A user's device clock is more than 10 minutes off | Client | Medium × medium | Mitigated: startup `info` and signed-time `INVALID` replies feed a lower median from at least 3 distinct nodes, so one lying node cannot shift it; heartbeat, keep, media state and attach use the offset. With fewer than 3 hints local time remains in use; a user-facing clock warning is planned |
| Spoofed NTP pushes a node's clock forward or back | Node host | Medium × low | Accept: the node is a cache and other replicas keep the data; [deployment](../manuals/bootstrap.md#clock) asks for authenticated time sync (chrony with NTS) |
| Clock step against per-second rate limits | `limits.*_per_second` | Low × low | Accept: a step resets or extends one second's count; restored refill and ban deadlines follow wall time after a restart |
| Fake send time in a message | Client | Low × medium | Accept: the app shows it as the sender's claim |
| TURN credential expiry on a skewed relay | `node.turn` | Low × low | Accept: the node and its relay belong to one operator |

### Compromised node host

Class 12 in detail. A remote code execution bug in `dyappd` gives the attacker the node's user,
its key, its stores and its network position; the defences keep it from the rest of the host and
from the cloud account. In place: the Debian unit runs `dyappd` as its own user with no
capabilities, a read-only system, `/proc` limited to its own processes, private IPC and keyrings,
`@system-service` system calls, execution only from `/usr` and a read-only `node.key`;
`IPAddressDeny` and the node's own `deny_dial` refuse cloud metadata and link-local addresses;
the TURN secret is a credential file. The container runs read-only with every capability dropped,
the default seccomp profile, a PID and memory limit, and host firewall rules for the same ranges
([container image](../manuals/bootstrap.md#container-image)). The operator manual lists
[signs](../manuals/bootstrap.md#signs-of-a-host-compromise) and a
[recovery runbook](../manuals/bootstrap.md#after-a-host-compromise).

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| Read cloud metadata credentials and take over the cloud account | Node RCE, network | Critical × medium | Fix: `IPAddressDeny`, `deny_dial` and the container firewall rules refuse `169.254.0.0/16`, `fe80::/10`, `fd00:ec2::254/128` and `100.100.100.200/32`. Accept: a provider whose metadata lives elsewhere needs a drop-in; an operator who allows a link-local resolver reopens its address, ports included |
| Escalate to root through the kernel or a setuid binary | Node RCE | Critical × low | Partial: no capabilities, `NoNewPrivileges`, `RestrictSUIDSGID`, a system call filter, no new namespaces. Planned: Landlock |
| Run a dropped binary or keep a foothold across restarts | Node RCE, disk write | High × medium | Partial: no execution outside `/usr`, a read-only system and `node.key`; the stores remain writable, so the runbook treats the data directory as infected. Planned: AIDE or auditd, a check of the key's fingerprint at start |
| Reach other services on the host or the LAN | Node RCE, network | High × medium | Partial: only IP, Unix and netlink sockets. Planned: a network namespace with nftables that allows only the node's own traffic; NAT64 for IPv6-only hosts |
| Read other users' files or mount filesystems | Node RCE | Medium × low | Partial: `ProtectHome`, `PrivateTmp`, `ProtectSystem=strict`. Planned: `RestrictFileSystems` |
| Exhaust the host's memory, processes or CPU | Node RCE, load | Medium × medium | Fix: `MemoryMax`, `TasksMax`, `CPUQuota` and the container's `--memory` and `--pids-limit` |

### Cloud host access

Class 23 in detail. Most nodes run on a rented VM, and whoever controls the hypervisor, the
volumes or the cloud account can reach it without the operator: provider staff, an attacker with
the operator's cloud credentials, or a compelled provider. The node ID is not its operator's
identity, so a stolen node key does not expose the operator's own account; the damage is to the
network and to the users the node serves. In place: `node.key` has mode 0600 and a
[compromise runbook](../manuals/bootstrap.md#node-key-compromise); nodes write no request
logs and no client IP to disk (the only addresses on disk are the peer cache, anchors and IP
groups the operator denied); the TURN secret lives in a separate root-owned file passed as a
credential; every record
a node holds is signed by its owner. Nothing is encrypted at rest, the binary is not checked at
start, and a hypervisor can read any VM's memory unless it is a confidential VM. The unit keeps
`dyappd` out of core dumps and swap, and the package seals the node key with `systemd-creds` to
the host key and, where the VM has one, its vTPM; `dyappd` reads the key from a path the host
protects as it chooses ([node key](../manuals/bootstrap.md#node-key)). The other disk-write
risks are accepted for v1 below.

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| Copy `node.key` from the volume, a snapshot or a backup and run a node under its peer ID: its proof-of-work DHT position, its local reputation with peers, a seed others pin as `host:port/<peer ID>` | Disk read | High × medium | Fix: `dyappd` reads the key from a path it does not interpret; the package seals it with `systemd-creds --with-key=auto`, so with a vTPM a copied volume alone does not open it ([node key](../manuals/bootstrap.md#node-key)). Accept: without a TPM the host key lies on the same disk, and a host without systemd uses a 0600 file, a passphrase or an encrypted volume; the [runbook](../manuals/bootstrap.md#node-key-compromise) moves a node whose key leaked to a new key, and impersonating a pinned seed also needs its address |
| Read the stores: mailbox addresses, sender keys, write token keys (one contact's envelopes per day, until the TTL), revoked token keys, sizes and times of envelopes, profiles, the search index, media manifests, the deny list | Disk read | Medium × medium | Accept: the same view as the node operator ([privacy](privacy.md)); profiles are public and envelopes from `rust/client` hold only MLS ciphertext |
| Read the TURN secret and mint relay credentials | Disk read (`turn.secret_file`), memory | Medium × medium | Accept: coturn's `total-quota` and `max-bps` bound the relay; the operator rotates the secret in the node and coturn together ([TURN relay](../manuals/bootstrap.md#turn-relay)) |
| Dump memory: the node key, the TURN secret, live TLS and Noise session keys, peer IPs of open connections, nonces and rate-limit state | Hypervisor | High × low | Accept: with the session keys and captured traffic the attacker sees the live requests a node operator sees, including client IPs; only a confidential VM (AMD SEV-SNP, Intel TDX) closes this. In place: `LimitCORE=0`, `MemorySwapMax=0` and a non-dumpable process keep the key out of crash dumps and swap, not out of a live hypervisor read |
| Replace the `dyappd` binary, the systemd unit or the config: a backdoored node that logs client IPs against keys, withholds or delays data, serves old profiles, points seeds at the attacker's nodes | Disk write | High × low | Accept: such a node is a hostile node (class 8) under an honest operator's name; it cannot forge signed records or read end-to-end content. No check at start for v1: whoever writes the disk can also replace any check that runs from it; signed releases verified at install are planned ([updates](../manuals/bootstrap.md#updates)), and Secure Boot with dm-verity is the host-side defence for an operator who needs it |
| Plant illegal media or records to expose the operator | Disk write | High × low | Accept for v1: the same legal exposure as class 14; only full-volume encryption (LUKS, a provider-encrypted volume with the operator's key) would make an offline write impossible, and that is the host's choice |
| Enlarge a stored/cached media file or shard BLOB, then let a peer request or repair trigger an OOM | Disk write | High × low | Fix: whole/cache file reads stop at 6 MiB plus one byte, and shard SQL excludes values over 1 MiB before Rust materializes them; remote peers cannot enlarge this state through validated writes |
| Enlarge another SQLite value or add excess rows, then trigger a read or maintenance scan | Disk write | High × low | Fix: every bootstrap SQLite connection rejects values over 8 MiB; collected results have hard row budgets (100 000 generally, 1000 received deny lists, 4096 revokes), while network pages keep their SQL limits. Excess local state returns an error; remote peers cannot create it through validated writes |
| Restore an old snapshot: an old deny list, a store without recent data, a key the operator already replaced | Snapshot restore | Medium × low | Accept: replication repairs missing data and other nodes refuse older profile versions; a revived replaced key is the key-theft row above, and the runbook's rotation covers it. For v1 the node does not detect that its state went back in time |
| Poison the peer cache or anchors so the node restarts into the attacker's nodes | Disk write | Medium × low | Accept: the configured seeds, pinned to peer IDs, and the routing defences of [ADR 0008](../decisions/0008-sybil-and-eclipse-defences.md) still apply |
| Forge a profile, a message, a media blob or a deny list of another node; read end-to-end content | Any | — | Not possible: these are signed by keys that never reach the node, or encrypted end to end once MLS lands |

### Attacks on the client

Class 24 in detail. Two adversaries aim at the user's own app rather than at a node. A hostile
contact sends through the nodes whatever MLS lets a group member send. A hostile node, a seed the
client joins through or a node it meets in the DHT, answers the client's requests with anything a
reply can carry. Neither can forge another person's signature or read end-to-end content; both can
send the client bytes that its parsers, decoders, store and network stack then handle.

In place in `rust/client`: edits and deletes apply only from the MLS-authenticated author, with
at most 64 pending operations; message time is bounded by a 60-second clock skew; chat text is at
most 64 KiB; attachment previews, MIME types and claimed dimensions are checked before use;
sticker archives, manifests and WebP frames have size, count, frame and duration limits and never
reach an OS decoder; media blobs are addressed by their SHA-256 and transport frames are capped;
profile links parse only the exact `dyapp-profile:1:` form with a canonical peer ID; desktop
notifications put peer text in as text nodes or escaped markup.

#### Hostile contact

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| A crafted full-size photo exploits or crashes a platform image decoder | Opened originals: the desktop webview, iOS ImageIO | High × medium | Fix: full peer photos are decoded by the core photo decoder, as on Android, and shown as pixels it produced; the platform decoder never sees peer bytes |
| A crafted preview or profile thumbnail | Chat previews, `Photo.thumbnail` | High × medium | In place: `check_preview` in core ([Injection](#injection)) |
| A contact floods messages and attachments until the client's disk is full | Mailbox, client store | Medium × medium | In place: each contact keeps at most 10,000 history items and 64 MiB of opened originals, with oldest-first eviction inside the insertion transaction and a separate global media limit. Replay/ACK metadata expires only after 31 days, beyond the 30-day sender retry window; block, mute and account state are unaffected. A blob shared with an under-limit contact is pinned rather than deleting that contact's media |
| A declared attachment size differs from the blob | Attachment metadata | Low × medium | In place: cached and fetched originals pass through one validator that requires the decrypted length to equal the declared size; mismatches are refused before retention or display |
| Hidden, bidi or lookalike characters in chat text, names and labels | Messages, profiles | Medium × medium | Fix: the core projects chat text as NFC, drops hidden controls and private-use characters, and caps combining marks. It preserves shaping joiners inside text and ordinary emoji variation selectors. Profiles keep their existing signed-field validation. [Homoglyphs](#homoglyphs-and-unicode-tricks) |
| Markup or script in peer text runs in the desktop webview | Messages, profiles, file names | High × low | Fix: peer text is inserted as text only, with tests that try script and markup in every field the webview shows |
| A contact edits or deletes another person's messages, or floods pending operations | Edit, delete | Medium × low | In place: only the authenticated author's operations apply; pending operations are capped |
| Timestamps far in the future pin a message on top | Message time | Low × medium | In place: the clock-skew bound |
| A link or QR code that opens something else than a profile | Paste, QR scan | Medium × low | Fix: every client sends pasted and scanned text, with a length cap, only through the core profile-link parser |
| A crafted sticker pack | Sticker install | High × low | In place: core archive, manifest and WebP checks |

#### Hostile node, seed or DHT peer

| Attack | Entry point | Impact × likelihood | Verdict |
|--------|-------------|---------------------|---------|
| Seeds or DHT provider records point the client at loopback, LAN, a company VPN or a third party, so it probes the user's home or company network or floods someone else | Seeds, `providers`, peer addresses | Medium × medium | Fix: the client runs the node dial guard below DNS, so private, CGNAT, ULA and link-local addresses are refused even behind a DNS name. Only the exact IPs of seeds the user or administrator configured are exempt, which keeps honest clients in a company VPN talking through an internal node; addresses learned from the network never widen the exemption. Residual: a company network on global addresses, common with IPv6, looks like the Internet to any range filter. There a hostile DHT peer can still make the client connect to internal hosts and learn from timing which ones answer. The client sends only a connect and a libp2p handshake, and the guard caps one /24 or /48 at 4 parallel and 10 failed connects a minute; tying failures to the referring peer is under research. Several private nodes finding each other through DHT need a per-network allowlist, still under research |
| A search node returns thousands of hits signed by fresh keys that claim proof of work, so the client fetches all of them and runs an Argon2 check on each | `search.query`, `search.get` | Medium × medium | In place: the client coalesces duplicate keys at their highest advertised version, keeps at most the requested limit (0 means 50, at most 200) per node, marks oversized replies partial and invalid, and Argon2 runs at most once per distinct owner across the whole search |
| A node fills a mailbox page with garbage envelopes | `mailbox.fetch` | Low × medium | Accept: each costs one failed MLS parse; frames are capped and the cross-check scores the node |
| A node demands a heavy, stale or replayed puzzle | Search puzzle | Low × medium | In place: the client refuses difficulty outside 1–12 bits and malformed/future/stale challenges, allocates fresh nonces, retries once and runs the solver with cancellation and the existing operation deadline |
| A node swaps media, serves old profiles or hides data | Media, profiles, mailbox | High × medium | Class 8 ([Hostile node](#hostile-node)): content addressing, version checks, cross-checks |
| A node's text reaches the UI | Error messages | Low × low | Accept: client errors carry local libp2p text and status codes, not text from the node, and the UI shows them as text |
| A hostile seed eclipses a new client: every node it hands out belongs to the attacker | Joining | High × medium | Accept for v0.0.1: the attacker can withhold data and observe metadata, not forge or read content; pinned built-in seeds are class 3. Research: whether a client should demand independent seeds or check the diversity of what they return, against the cost of more seed operators |
| A DHT swarm or local writer fills the client's endpoint cache with attackers | Joining, `node-cache-*` | High × medium | In place: explicit seeds always run first; the file is bounded per network, IP group and Peer ID, and fallback revalidates Peer ID, PoW, identify network and ordinary protocol responses without restoring persisted reputation. Residual: a multi-group swarm or local disk writer can exhaust the four fallback attempts and deny joining, but cannot bypass authentication or correctness checks |

## Out of scope

- Global passive adversaries correlating traffic across the network.
- Denial of service at the network layer (volumetric floods below libp2p); operators use their
  hosting's protection.
- A compromised operating system on a user's device.
- Legal procedures, abuse desks and appeals: abuse response is technical only, an accepted
  residual risk ([illegal content](#illegal-content-and-legal-pressure)).
