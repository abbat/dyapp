# Architecture Decision Records

An ADR records one decision that is hard to reverse, surprising without context, or a real
trade-off. Routine choices do not need one.

## Process

1. Copy [template.md](template.md) to `NNNN-short-title.md` (next free number, four digits).
2. Fill it in. Status starts as **Proposed**.
3. Merge it with the change it describes; set status to **Accepted**.
4. To change an accepted decision, update its ADR in the same change and set a new date. ADRs
   describe current decisions only; git history keeps earlier versions.

ADRs are written by hand. Agents only propose one; a person confirms it before it is added. API
docs are covered in [documentation.md](../development/documentation.md).

## Where to record a decision

Record an area-specific decision and its rationale in the relevant contract page.
Keep a standalone ADR when the rationale spans several areas and has no single
home. Use the template for those decisions. When moving a decision, retain
rejected alternatives that would otherwise be tempting to repeat.

## Triggers

Practice A5. A commit that makes one of these changes cites the decision in an
`ADR: docs/area/page.md#anchor` or `ADR: docs/decisions/NNNN-title.md` trailer.
The target must exist in the triggering commit.

- a new crate (an added `Cargo.toml` with `[package]`);
- a new direct dependency: a new name in a `Cargo.toml` dependency table (path dependencies on our
  own crates and `workspace = true` reuses excepted) or a new Gradle coordinate;
- a wire-format change: any change to `proto/*.proto`;
- a storage-schema change: an added or removed Rust line with SQL schema text (`CREATE`, `ALTER`
  or `DROP TABLE`/`INDEX`, `PRAGMA user_version`, or a backticked column with an SQLite type).

The development-only `tools/rust-functions` parser and its existing direct dependencies
(`syn`, `proc-macro2`, `quote`, `serde_json`) are exempt: they support source checks without
changing application architecture. New dependency names in that crate still trigger review;
application crates, wire formats and storage schemas retain their normal requirements.

The ADR must exist in that commit. An existing ADR that already covers the change is enough, for
example [the node storage contract](../architecture/bootstrap.md#storage-on-a-node) for a new SQLite table; otherwise the commit adds or
updates one, which a person confirms first. A trigger that records no decision an agent would
otherwise get wrong (a routine tool or test dependency, a column added under an existing ADR's
rules) carries `ADR: none — <reason>` instead, with a reason of at least ten characters.
`ADR: none - <reason>` is also accepted.
`tests/scripts/check-adr.py` checks the commits after `ADR_BASE` (the push or PR base in CI,
`origin/main` locally) in the quality step (`make quality`, CI job quality) and lists each trigger
with its commit. The `commit-msg` hook also checks the proposed trailer against the staged files
before recording a commit. History is not rewritten and pushed commits are not listed: a missed trailer
fails only the push that carries it.

## Index

| # | Title |
|---|-------|
| [0002](0002-rust-core-native-apps-tauri-desktop.md) | Rust core with native mobile apps and Tauri desktop |
| [0003](0003-public-signed-profile-encrypted-private-data.md) | Public signed profile, end-to-end encrypted private data |
| [0004](0004-identity-keys.md) | Long-lived Ed25519 identity key |
| [0005](0005-openmls-end-to-end-encryption.md) | End-to-end encryption with MLS (openmls) |
| [0006](0006-transport-keys-separate-from-identity.md) | Transport keys are separate from the user's identity key |
| [0007](0007-open-bootstrap-network.md) | Open bootstrap network with DHT and no commercial relays |
| [0008](0008-sybil-and-eclipse-defences.md) | rust-libp2p with layered Sybil and eclipse defences |
| [0009](0009-message-delivery-and-storage.md) | Message delivery, offline storage and replication |
| [0010](0010-data-sync-without-automerge.md) | Data sync without Automerge: signed profile versions and HLC-ordered messages |
| [0011](0011-best-effort-deletion.md) | Deletion is a signed request, honoured best effort |
| [0012](0012-private-p2p-interactions.md) | Interactions between users are private P2P signals |
| [0013](0013-video-calls-one-to-one.md) | One-to-one video calls over libwebrtc, always end-to-end |
| [0019](0019-device-directory-and-keypackage-rendezvous.md) | Device directory and KeyPackage rendezvous |
| [0020](0020-dyappd-release-channels.md) | dyappd release channels: GitHub Releases and GHCR with build provenance |
| [0021](0021-ai-review-human-merge.md) | AI review with a human merge |
| [0036](0036-search-visibility.md) | Search visibility is separate from profile deletion |
| [0040](0040-device-linking.md) | Device linking without history |
| [0041](0041-adaptive-swarm-defence.md) | Adaptive node-local defence against coordinated agent swarms |

All listed ADRs are accepted. The [bootstrap operator manual](../manuals/bootstrap.md#updates)
records the rationale for deferring automatic updates, including the rejected v0.0.1 TUF proposal.
