# Security posture

This page links current controls and residual exposure; it does not claim that dyapp is immune to
attack or that every attack is economically unprofitable. Costs marked **measured** come from the
linked fixture, while **modelled** costs depend on their stated hardware and behaviour assumptions.
There is no external security audit yet.

## Cost and payoff by vector

| Vector | Cost and control today | What a successful attacker obtains |
|---|---|---|
| Fake profiles and search pollution | Signed profiles require the default 11-bit profile proof; newcomers are limited to a 30-day/10% record-byte quota. Daily 8-bit heartbeat attendance is a **modelled** 190.2 core-hours/day for 1M fakes using the **measured** 2.674 ms/hash fixture, before initial proofs and other work. Less-frequent heartbeats within the TTL reduce that average cost. Established fakes and distributed solvers remain possible ([capacity model](../architecture/search-capacity.md#defence-model-and-self-check), [search controls](../architecture/bootstrap.md#search)). | Public profile placement, search pollution and denial of service. The attacker does not gain the plaintext of other users' MLS messages. Public profile fields themselves are intentionally readable. |
| Connection/request floods | Per-peer and IP-group limits, fair queues and load puzzles bound admitted work. Defaults include 100 requests/s per peer, 10 media requests/s and a 768 MiB memory guard; a distributed attacker can exceed any single-group assumption ([rate limits](../architecture/bootstrap.md#rate-limiting), [resource guards](../architecture/bootstrap.md#resource-guards)). | Service degradation and queue competition, not identity keys or message plaintext. There is no uptime guarantee against a sufficiently distributed flood. |
| Malformed protocol/media input | The reviewed [untrusted-input inventory](untrusted-inputs.csv) maps decoders to guards. The 26-target matrix fuzzes for 60 seconds per target on push and one hour nightly; missing guards and incomplete evidence fail CI ([fuzz workflow](../../.github/workflows/fuzz.yml), [fuzzing](../testing/README.md#fuzzing)). Fuzzing is evidence, not proof that no crash or allocation bug remains. | A parser bug may cause denial of service or expose a process compromise. No claim is made that the current corpus finds every such bug. |
| Hostile attachments, previews and stickers | Media, image pixels, archives and decoded sizes are bounded; runtime values bind separately from storage fragments. The same fuzz matrix includes media, preview, photo, strip, TAR and WebP targets ([inventory](untrusted-inputs.csv), [media limits](../architecture/bootstrap.md#resource-guards)). | Storage/bandwidth consumption and possible decoder attack surface. Recipient devices still process untrusted media; limits do not establish content safety. |
| Compromised bootstrap node | The operator gets the node's own key/configured secrets, public profiles, mailbox/media ciphertext and protocol metadata. Envelopes default to 24 h and attachments to 168 h, but repair and backup copies can extend retention ([retention](privacy.md#retention), [threat model](threat-model.md)). | Social-graph and timing metadata, public profile fields, ciphertext and any node-secret access. Current MLS content and user identity/device private keys are not supposed to be present on the node. Metadata remains useful and this is an accepted exposure. |
| Compromised client device | The local Store is plain SQLite; MLS state and managed originals are sealed, with platform key-store protection varying by platform and user choice. Notices can optionally expose sender/message text to the OS notification service ([privacy](privacy.md), [local notices](privacy.md#local-notices)). | Locally retained plaintext messages, contacts, profile/cache data and accessible keys. Full-device compromise is outside an application-only anonymity guarantee. |
| Forged release/update | Tagged releases require protected maintainer approval and verified build provenance for every Release file and the GHCR image. Ordinary CI and the same-source dry-run supply optional candidate evidence. Provenance proves source/build origin, not safety or freshness ([release controls](../operations/deployment.md#release-approval-and-checklist)). | A compromised maintainer/GitHub trust root can publish a malicious version. Users must still apply the update and verify provenance; unsigned Apple packages retain their separate self-build boundary. |

## Accepted residual exposure

- Profiles and their optional sensitive fields are public by design; stable Peer IDs, IPs, connection
  timing and mailbox metadata are visible to the relevant peers/operators ([field visibility](privacy.md#field-visibility)).
- Remote deletion is best effort. Replicas, backups, screenshots and nodes that miss an acknowledgement
  may retain copies; repair can extend an unread envelope's TTL ([retention](privacy.md#retention)).
- Established fake identities, Sybil distribution and honest-looking malicious nodes remain possible.
  Quotas and proof of work raise cost but do not prove humanity ([accepted residuals](../architecture/search-capacity.md#adversary)).
- The client Store is plain SQLite, and OS notification/clipboard services have their own retention.
  No anonymity, physical-erasure or complete metadata-hiding guarantee is made ([privacy](privacy.md)).
- macOS/iOS release files are unsigned and not notarized in this release process; account-free CI
  evidence does not turn them into generally installable signed applications ([release inventory](../operations/deployment.md#getting-a-release)).

## Verification and OpenSSF mapping

| Control | Current evidence |
|---|---|
| Private intake and fix SLO | [Security policy](../../.github/SECURITY.md), [vulnerability disclosure](assurance.md#vulnerability-disclosure), and the [emergency release path](../operations/deployment.md#emergency-security-fix). |
| SAST and workflow analysis | CodeQL across the configured languages plus offline zizmor/actionlint checks in CI ([CI matrix](../development/ci-matrix.md)). |
| Dependency/supply-chain review | cargo-audit/deny, OSV-Scanner, dependency-age and advisory-ignore checks, SBOMs and OpenSSF Scorecard ([assurance](assurance.md#openssf-scorecard)). |
| Fuzzing and regression testing | The 26-target push/nightly matrix, corpus/crash artifacts, unit/integration/property/mutation gates ([testing](../testing/README.md)). |
| Release provenance | Sigstore build attestations for the complete Release inventory and GHCR image, verified before publication ([release controls](../operations/deployment.md#release-approval-and-checklist)). |
| Best Practices badge | The registered questionnaire remains at InProgress; this page does not claim passing level ([assurance](assurance.md#openssf-scorecard)). |

### Why

The page publishes traceable controls instead of unverifiable deterrence claims. CPU figures are not
converted into dollar prices: hardware, utilization and attacker behaviour vary, and the linked
model explicitly permits cheaper attendance and distributed solving. Open cells, accepted risks and
local-device exposure remain visible so a reviewer can challenge the evidence rather than infer a
guarantee from security terminology.
