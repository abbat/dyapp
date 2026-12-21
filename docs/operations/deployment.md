# Deployment Guide

## Overview

> ⚠️ **Not production-ready.** Chats are MLS-encrypted end to end, but calls are not encrypted
> yet, a node sees metadata (mailbox, time, size bucket, sender IP), Windows and Apple packages
> lack platform signatures, and the code has had no outside security audit. Release files and the
> container image do carry signed build provenance. The node checks Ed25519 signatures: the owner's on profiles, the
> sender's on envelopes and the device's on mailbox reads. See [Encryption & Security Status](../security/encryption.md).

dyapp is **fully distributed** — each participant runs their own client. No central servers required (bootstrap servers are optional for peer discovery & message relay).

## Deployment Models

### Model 1: Completely Decentralized (No Bootstrap)

Planned: clients do not run a libp2p node yet, so today every client goes through bootstrap
nodes (Model 2).

```text
Device A (iOS)
  ├─ P2P client
  ├─ Signed profile sync
  ├─ E2E encryption (planned)
  └─ DHT node

Device B (Android)
  ├─ P2P client
  ├─ Signed profile sync
  ├─ E2E encryption (planned)
  └─ DHT node

Device C (macOS)
  ├─ P2P client
  ├─ Signed profile sync
  ├─ E2E encryption (planned)
  └─ DHT node

Peer discovery: DHT mesh (no central coordination)
Message relay: P2P direct or gossip via other peers
```

**Pros:**

- Zero infrastructure cost
- No operator holds profiles or mailboxes; peers still see each other's IP addresses

**Cons:**

- Slower peer discovery (DHT bootstrap takes time)
- Offline messages require custom relay (implement P2P gossip)

### Model 2: Bootstrap Nodes (Recommended)

```text
Dedicated Bootstrap Nodes (1-3 instances)
  ├─ libp2p node protocol (profiles and mailbox today)
  ├─ Profile index (search by age/location)
  ├─ Peer discovery (announce presence)
  └─ Replication (whole records to 5 points; Reed-Solomon K ≤ 6/M = 4 for larger media, see ADR 0009)

                    ↓ (plaintext today; encryption planned)

Users (iOS/Android/macOS/Linux)
  └─ Mailbox per recipient device on its five replica nodes; a watching fetch gets new envelopes pushed
```

**Pros:**

- Fast peer discovery (IP:port from bootstrap)
- Offline message delivery
- Profile searching
- Node failure tolerance: acceptors replicate messages, profiles and media up to 1 MiB to five
  DHT points and acknowledge two distinct stores; larger media up to 6 MiB confirms two
  manifest holders and K shard indices. Nodes repair mailboxes and profiles.
  Media uses the store DHT, so enable both `store` and `media` on its selected holders.
  Owner keeps repair missing media copies/shards within the shared 75 % traffic budget
  ([replication](../architecture/bootstrap.md#replication-and-repair)).

**Cons:**

- Need to operate 1-3 servers (~$10-50/month)
- Bootstrap sees peer IDs, IPs, who messages whom, age, location — and all content until client crypto exists ([Privacy](../security/privacy.md))

### Model 3: Hybrid (DHT + Optional Bootstrap)

```text
Primary: DHT peer discovery (free, takes 30-60 sec)
Fallback: Bootstrap nodes (fast, 1-2 sec)

Example: User opens app
  1. Try DHT for 2 seconds
  2. If slow, query bootstrap
  3. Both return results, user sees merged list
```

## Running a node

Installing, configuring and operating a `dyappd` bootstrap node (the Debian 12 package, the
container image, the node key, every configuration option, monitoring, updates, backups and
security) is described in the
[Bootstrap node operator manual](../manuals/bootstrap.md)
([Russian](../manuals/bootstrap.ru.md)). This page keeps the network-level view and the
developer setup.

### Getting a release

A `vX.Y.Z` tag starts the workflow that builds and publishes the artifacts below.
Download published files from [GitHub Releases](https://github.com/abbat/dyapp/releases).
To build the Debian packages and Linux tarballs locally, run `make deb` from a commit you trust.
See [ADR 0020](../decisions/0020-dyappd-release-channels.md) for the bootstrap release channels.

| Artifact | Where |
|----------|-------|
| Debian 12 package `dyappd_X.Y.Z_amd64.deb` | GitHub Releases of `abbat/dyapp` |
| Linux desktop package `dyapp_X.Y.Z_amd64.deb` | Same GitHub Release |
| Linux desktop tarball `dyapp-X.Y.Z-x86_64-linux-gnu.tar.gz` | Same GitHub Release. The separate [Linux package acceptance workflow](../../.github/workflows/linux-package-acceptance.yml) checks package installation and tarball launch. |
| Windows portable ZIP `dyapp-X.Y.Z-x86_64-windows.zip` | Same release, after native Windows UI smoke |
| macOS ZIP `dyapp-X.Y.Z-universal-macos-unsigned.zip`, iOS IPA `dyapp-X.Y.Z-arm64-ios-unsigned.ipa` | Same release. The macOS bundle is ad hoc signed, and the iOS archive is unsigned. Signing, notarization and device installs are left to an account holder ([macOS](../manuals/macos.md), [iOS](../manuals/ios.md)) |
| Tarball `dyappd-X.Y.Z-x86_64-linux-gnu.tar.gz` | GitHub Releases |
| SPDX SBOMs `dyappd-X.Y.Z.spdx.json`, `dyapp-X.Y.Z.spdx.json` and `dyapp-X.Y.Z-{android,ios,macos,windows}.spdx.json`, plus `SHA256SUMS` | GitHub Releases |
| Container image | `ghcr.io/abbat/dyappd:X.Y.Z` |

Check the files and the image before installing; every one carries a signed build provenance
attestation from this repository's `release.yml`. After downloading the release files and
checking their hashes, verify every artifact, including the SBOMs and checksum inventory:

```bash
sha256sum -c SHA256SUMS
for file in \
  dyappd_X.Y.Z_amd64.deb \
  dyappd-X.Y.Z-x86_64-linux-gnu.tar.gz \
  dyappd-X.Y.Z.spdx.json \
  dyapp_X.Y.Z_amd64.deb \
  dyapp-X.Y.Z-x86_64-linux-gnu.tar.gz \
  dyapp-X.Y.Z.spdx.json \
  dyapp-X.Y.Z-{android,ios,macos,windows}.spdx.json \
  dyapp-X.Y.Z-x86_64-windows.zip \
  dyapp-X.Y.Z-android.apk \
  dyapp-X.Y.Z-universal-macos-unsigned.zip \
  dyapp-X.Y.Z-arm64-ios-unsigned.ipa \
  SHA256SUMS
do
  gh attestation verify "$file" --repo abbat/dyapp
done
gh attestation verify oci://ghcr.io/abbat/dyappd:X.Y.Z --repo abbat/dyapp
```

### Release tag policy

The release owner chooses the commit and creates the version tag `vX.Y.Z`. The optional
[candidate checklist](../development/build.md#release-candidate-and-tag-checks) collects CI and
rehearsal evidence for that decision. The tag starts the release workflow independently of the
ordinary CI result.

- Retry a transient release failure with the same tag and commit.
- If a fix requires a different commit, the release owner may move the tag only while the version
  is unpublished. Cancel any active release run first and confirm that the version has no public
  GitHub Release, container image or update-feed entry before moving the tag.
- Once any of those outputs is public, keep the tag and source commit fixed. Ship code or artifact
  fixes under a new patch version. If only Pages deployment failed, recover the feed from the
  existing release using the procedure below.

### Release approval and checklist

Android signing verifies the signed APK's
hardening and alignment, then Android installation checks its launcher resources and launches it
on the emulator. These jobs run before publication. The `release - checklist` job verifies the
tag, checkout, package versions and changelog entry. Its JSON and Markdown reports list escape
hatches since the previous release and accepted C1/C2 risks. The candidate report requires a
current `dyappd-release-qa` receipt from the rehearsal of the selected commit. It links the
exact daemon bytes exercised by the Debian 12 and Docker tests.
The protected `release` environment requires maintainer approval before `release - publish` can start.

The publish job creates attestations for the complete release inventory and the GHCR image, then
runs `release-checklist.py attest` with the GHCR repository and the same pushed digest before
creating the GitHub Release. Missing, additional or
unattested files fail closed. The update feed is not a C9 release artifact: it is derived from
attested packages and protected by the separate Pages trust boundary described below.

#### Why

The manual dry-run builds and smoke-tests the release without production signing or publishing.
It uploads the six SPDX files and their checksum list as `release-rehearsal-sboms`. A separate
job recomputes the checksum list from every downloaded SPDX file before it publishes
attestations for the SPDX files, their checksum list,
the Linux client packages and the Windows ZIP. It verifies those attestations against the release workflow,
source ref and commit. The final human gate is the protected
environment approval after all release checks.
C9 covers downloadable Release files and the GHCR image; signing the Pages feed for clients would
require a separate key-management and trust design and is not part of this release.

### Emergency security fix

Use the existing private GitHub Security Advisory, not a public issue. The maintainer records the
affected versions, severity, reporter and disclosure decision there; local tracker entries stay
private until disclosure. Keep identity/node keys, user data and third-party secrets out of the
report and patch. A shared-core fix evaluates dyappd and every client, including platform adapters.

1. Add a regression test naming the GHSA or CVE and validate the fix with focused tests and
   `make quality`. Do not weaken a gate or reuse an accepted-risk exception to hide the defect.
2. Increment the patch version in every release manifest and add the single changelog entry. Run
   the same-source manual `release.yml` dry-run and the ordinary full CI gates. A critical fix does
   not bypass the release checklist or protected `release` approval.
3. Publish a **new patch tag**, never replace or rewrite an existing release. The workflow builds
   and tests dyappd, Linux DEB/tarball, Windows ZIP, signed Android APK, unsigned macOS ZIP and iOS
   IPA, six SPDX SBOMs and the GHCR image. It verifies every Release file and the image attestation
   before creating the GitHub Release, then updates the verified client feed.
4. Publish the GitHub Security Advisory with the fixed version and link the GitHub Release. That
   advisory, release and update feed are the current announcement channels; there is no project
   mailing list or store announcement channel. Apple artifacts remain unsigned, so their users
   follow the self-build/signing manuals for the fixed tag.
5. Complete the A8 postmortem and vulnerability-SLO record. Do not publish private reporter details
   or exploit material beyond what the coordinated advisory decision permits.

There is no provisioned private fork or private CI for an embargoed patch. Before public disclosure,
only local/private validation is available; full public CI and the release dry-run run after the
maintainer chooses to publish the fix. Do not claim confidential end-to-end CI acceptance. If that
limitation is unacceptable for a specific report, the maintainer must arrange and approve a private
environment before using it.

#### Tabletop contract

A hypothetical post-release v0.0.2 shared envelope-decoder fix becomes v0.0.3: private advisory and
triage, private local patch with a GHSA regression, coordinated disclosure, all-manifest version
bump, dry-run and public CI, protected approval, v0.0.3 artifacts for every platform, attestation
verification, advisory/Release/feed announcement and A8 follow-up. No public issue, artifact
replacement or unsupported signed-Apple promise is part of this path. The walkthrough record stays
in the tracker until the policy is exercised by a real advisory.

The Linux client SBOM lists Rust packages from the separate `clients/linux` Cargo project.
It does not inventory native system libraries such as WebKitGTK or Debian package dependencies.

The release owner decides when to create the tag. Publication waits for the release builds,
package and install checks, and the protected release approval. The feed advertises verified
Apple release versions as `build-from-source`. The official release page links to the macOS and
iOS manuals for signing and installation at the published tag.

The tagged release workflow verifies published client packages, stages a
`stable-update-feed` workflow artifact, then packages only the verified JSON
at `updates/v1/stable.json` for the dependent `release - Pages` job. Tagged
release workflows are serialized through deployment, so a later tag checks
the feed from the previous completed release. Any verification, staging or
Pages failure fails the release workflow; a failure before deployment leaves
the previous verified feed in place. A missing prior feed is accepted only for
the initial `v0.0.1` tag.

Pages uses the **GitHub Actions** source and HTTPS enforcement. To recover the feed for an
already published release, run `recover update feed` from `main` with the published tag.
It runs the current verifier against the tag checkout and verifies the published assets and
their attestations before deploying through the `github-pages` environment. Tagged releases
and recovery runs share the feed concurrency group. The `github-pages` environment allows
`v*.*.*` tags for release publication and the `main` branch for recovery. After deployment, verify
`https://abbat.github.io/dyapp/updates/v1/stable.json` over HTTPS, checking
its schema, content and cache behaviour. Until this live setup and smoke test
succeed, clients must treat the proposed URL as unavailable. See
[client updates](../design/client-updates.md) for the trust and rollback rules.

### Search visibility during rollout

Hide from search sends a signed tombstone to search nodes only, leaving direct profile and
KeyPackage lookup available by known Peer ID. Older clients that send the same tombstone to
profile storage interrupt direct lookup; update those clients before relying on Hide for
continued messaging. Search nodes that never receive the withdrawal may keep listing the old
profile. Cooperating nodes retain final-removal tombstones only until their configured profile
TTL (30 days by default), so neither mixed-version rollout nor expiry guarantees permanent,
network-wide removal. See [ADR 0036](../decisions/0036-search-visibility.md).

Before acting on an abuse report, check its evidence and never apply a received deny list unread.
Project maintainers never ask operators for node keys, recovery codes, backups, or node logs.
Report vulnerabilities through the [security policy](../../.github/SECURITY.md).
For abuse reports and lawful-access requests, see [Abuse reports and legal
requests](abuse-and-legal-requests.md).

## Development

### Development quick start

`dyappd info` and the other [client commands](../architecture/bootstrap.md#client-commands) are the
libp2p client for scripts and manual checks.

**In Docker (no host Rust toolchain needed).** The network-test image builds `dyappd`
(`tests/docker/Dockerfile.network-test`):

```bash
make prepare            # builds the dev, UI-test and network-test images
make test-integration   # integration tests, three dyappd containers on an internal network,
                        # and a 5-minute memory plateau on release binaries

# Manual check in a throwaway, network-less container:
docker run --rm --network none --user 1000:1000 --tmpfs /tmp:rw,exec,mode=1777 \
  -e DYAPPD_STORAGE_DIR=/tmp/node dyapp:network-test bash -c '
    export DYAPPD_NETWORK_ID_POW_BITS=8
    build/debug/dyappd keygen
    build/debug/dyappd &
    sleep 3
    build/debug/dyappd info [::1]:33445
    kill %1'
# → {"max_profile_bytes":1048576,"roles":["ROLE_STORE","ROLE_SEARCH"],"status":"STATUS_OK"}
```

**With a local Rust 1.99 toolchain:**

```bash
export DYAPPD_STORAGE_DIR=build/tmp/node DYAPPD_NETWORK_ID_POW_BITS=8
cargo run --package dyapp-bootstrap --bin dyappd -- keygen
cargo run --package dyapp-bootstrap --bin dyappd &
cargo run --package dyapp-bootstrap --bin dyappd -- info [::1]:33445
```

Prerequisites: Rust 1.99 (`rust-toolchain.toml`) and a C compiler for the
bundled SQLite, or Docker for the containerised path.

### Multi-node cluster

Nodes join through `seeds` and find each other over Kademlia. A client writes a profile or an
envelope to one node, which replicates it whole to 5 DHT points; nodes repair mailbox replicas between themselves
([replication and repair](../architecture/bootstrap.md#replication-and-repair)). Profile repair
and Reed-Solomon media up to 6 MiB are implemented. Owner-signed keeps trigger batched media
repair of missing items; no repair runs while the owner remains offline.

## Client Configuration (planned)

No platform app connects to a bootstrap server yet, and there is no client API
for configuring bootstrap addresses. The intended behaviour is a
built-in list of bootstrap URLs plus a user-editable setting.

## Next Steps

Planned work for the node is listed in
[Bootstrap: Limitations & Future](../architecture/bootstrap.md#limitations--future).

## References

- [Bootstrap node operator manual](../manuals/bootstrap.md)
- [Bootstrap Server Architecture](../architecture/bootstrap.md)
- [Testing & CI/CD](../testing/README.md)
