# Security Assurance

How the project measures its own security practices and handles reported vulnerabilities.
The `pr-guard` workflow runs its checker from the trusted base commit and extracts only PR
workflow files for static linting; it does not check out or run the PR tree.

The [exception audit inventory](../development/practices.md#exception-audit-inventory)
lists every repository and GitHub-side waiver source. Each monthly review is a
recurring tracker task, not a page in `docs/`; current advisory explanations below are inputs to it.

## OpenSSF Scorecard

Practice C3. `.github/workflows/scorecard.yml` runs
[OpenSSF Scorecard](https://github.com/ossf/scorecard) (scorecard-action 2.6.0) every Monday, after
each push to `main` and on demand:

- job **scorecard - publish** uploads the SARIF result to code scanning (the repository's Security
  tab) and publishes the result to the Scorecard API, which serves the public score. Scorecard
  verifies this job before it accepts the result, so it has no `run` steps and uses only approved
  actions.
- job **scorecard - score** runs Scorecard again with JSON output, and
  `tests/scripts/check-scorecard.py` reports the aggregate against `[scorecard] score` in
  `tests/scripts/baselines.toml`. Below the reference or the target of 7.0, the job summary lists
  weak checks and reported vulnerability IDs. Artifact **`scorecard`** keeps the JSON.
  Scorecard execution, report validation and publication can still fail their jobs.

### Why

The aggregate is advisory because independent review is unavailable in the single-maintainer
workflow. CodeQL, dependency audit and the existing security checks enforce their own policies.

The first run (2026-10-19, before `SECURITY.md`) scored 5.9. With `SECURITY.md`,
digest-pinned images, hash-pinned flake8 and the OSV exceptions it rose to 6.8.
The 2026-10-20 run on `fd8c98b` measured 7.3. CI-Tests scores only merged pull requests among
the recent commits; once the last one left that window the check became inconclusive and dropped
out of the average. After the local `tests/docker/Dockerfile.linux-test` was added, Scorecard
counted one more unpinned local base image and the score fell from 7.2 to 7.1.
An early 2026-10-23 run scored 6.5: Vulnerabilities found 13 OSV advisories and scored 0.
After the Android dependency fixes, [the main run](https://github.com/abbat/dyapp/actions/runs/39944202407)
scored 7.3, and Vulnerabilities scored 10 with zero findings. The December 14 run on the
recreated repository scored 6.9 with zero points for Code-Review and Branch-Protection.
The zero branch-protection score is an accepted advisory result of the approved direct-main
policy, not an invalid report or a requirement to restore a blocking rule.

The workspace, desktop and fuzz locks use `rusqlite` 0.41.0 with bundled SQLite 3.54.1
(`libsqlite3-sys` 0.39.1). This includes the fix for
[RUSTSEC-2026-0459](https://rustsec.org/advisories/RUSTSEC-2026-0459.html): a crafted database
and sibling WAL with inconsistent page sizes could otherwise expose page-cache memory.
Keep all five locks aligned when updating the shared storage dependency.
`cargo audit` and `cargo deny` enumerate every tracked lockfile, including the independent desktop,
fuzz and rust-functions workspaces, so these policies are not limited to the root workspace.

**Exceptions.** Scorecard's Vulnerabilities check runs OSV-Scanner over supported manifests.
OSV-Scanner reads `osv-scanner.toml` from the scanned manifest's directory; a root exception
therefore does not cover a child directory. Each reviewed exception needs a reason tied to its
scan source (no fixed version reachable, a code path the project never takes). cargo-deny keeps
its own list in `deny.toml`. The root `osv-scanner.toml` holds the workspace exceptions; every
other `osv-scanner.toml` (clients, fuzz) repeats them verbatim, because the desktop and fuzz locks
link the workspace crates, and an entry whose crate a lock lacks has no effect there.
`tests/scripts/check-advisory-ignores.py` fails when a copy is missing or differs, so a lock that
gains a workspace crate cannot raise an unreviewed Scorecard finding. cargo-deny reports
`unsound` advisories only for direct workspace dependencies (its default), so the transitive lru
advisory needs an exception only in the OSV files. The Windows
lock accepts the unmaintained zvariant, zbus_names and zvariant_derive through
tauri-plugin-single-instance, whose zbus 5 dependency is Linux-only and never compiled there; the
Linux lock has none of them, as zbus 6 absorbs those crates.
The macOS OSV file adds GTK's `glib`/`proc-macro-error` advisories and the
three zbus 5 companion advisories to the workspace ones. Their pinned Tauri, tray, menu and
notification dependency edges select Linux/BSD or explicitly exclude macOS, so neither native
macOS architecture compiles them.
The `glib` 0.18.5 alert is accepted on Linux until Tauri's GTK 3 stack can use the fixed 0.20
series: the affected `VariantStrIter` API is not used by the app. The Windows alert was dismissed
because this Linux dependency is not compiled for Windows.
Pinned-Dependencies cannot pin the locally built `dyapp:*` base images or a stage of the same
Dockerfile; those findings are dismissed in code scanning as false positives, and so is the
Gradle wrapper JAR under Binary-Artifacts (the checked-in Gradle bootstrap).

**2026-10-23 Scorecard investigation.** The 13 Vulnerabilities findings remained after
reviewing the GitHub alerts because Scorecard runs its own OSV scan. Four Rust advisories
(`RUSTSEC-2026-0374`, `RUSTSEC-2026-0330`, `RUSTSEC-2026-0331`, `RUSTSEC-2026-0173`)
occur in both the root and `tests/fuzz/Cargo.lock`; at the time, only the root
`osv-scanner.toml` covered them. The other nine GHSA IDs match Maven artifacts listed in
`clients/android/gradle/verification-metadata.xml`; that directory had no
`osv-scanner.toml`. The four fuzz exceptions were added after confirming the same dependency
paths and reasons as the root lockfile. The nine Android findings were traced to the Gradle build classpath and verification
metadata; none appears in `:app:dependencies --configuration debugRuntimeClasspath`. The root
`settings.gradle` now substitutes fixed versions of commons-lang3, jose4j, Bouncy Castle and
jdom2 before resolution, as well as the already selected fixed httpclient and Kotlin plugin
versions. The old verification entries were removed and new artifact checksums recorded.
Android CI passed, and the next main Scorecard run reported zero vulnerabilities without new
exceptions. Its score artifact is in the linked run above.
[OSV-Scanner configuration](https://github.com/google/osv-scanner/blob/main/docs/configuration.md)
scopes exceptions to a scan source's directory; [supported manifests](https://github.com/google/osv-scanner/blob/main/docs/supported_languages_and_lockfiles.md)
include Cargo locks and Gradle verification metadata.
The new `RUSTSEC-2026-0385` for `ctutils 0.4.3` was addressed by updating both affected Cargo
locks to the fixed `0.4.4`; the main Scorecard run above confirmed zero findings.
Review dates are recorded with each active exception. The Dalek 4.1.3 exception is due on
2027-01-22. The affected
AVX-512 backend requires a nightly compiler for that version, and release builds use stable.
The lockfiles also contain fixed Dalek 5.1.0, while OpenMLS still resolves 4.1.3.
See the [Dalek advisory](https://rustsec.org/advisories/RUSTSEC-2026-0620.html).

The recurring exceptions are due for review on 2027-01-22. On 2026-12-28 the maintainer
authorized moving the prior 2027-01-08 reviews by two weeks; the dependency migrations remain
open. UniFFI's Askama generator still uses `basic-toml`. The current `if-watch` requires
`netlink-packet-core` 0.8, while the 0.9 release drops its `paste` dependency.
`basic-toml` and `paste` run at build time. The [MLS provider migration](openmls-curve-migration.md)
removed the exceptions for the old libcrux KEM and annotation macros.

On 2026-12-12 the maintainer accepted `RUSTSEC-2026-0543`; its current review date is 2027-01-22.
`chrono` appears only as an inactive optional `serde_with` dependency in the desktop lockfiles
through `tauri-utils`; `cargo tree --target all -i chrono` is empty for Linux, macOS and Windows.
Released `serde_with` 3.25.0 retains that optional edge, so manually pruning the locks would be
regenerated and a fork would add maintenance risk without changing shipped code. Review the
exception with the next whole Tauri graph update, or immediately if the feature is activated.

The direct Linux `zbus` 6.12.0 dependency includes the `RUSTSEC-2026-0740` and
`RUSTSEC-2026-0752` fixes. The macOS and Windows plugin graphs select `zbus` 5.19.3 with the
`RUSTSEC-2026-0724` and `RUSTSEC-2026-0752` fixes. None of these advisories needs an exception.

The desktop locks still resolve GTK 0.18. [Tauri 2.13](https://v2.tauri.app/blog/tauri-2.13/)
moves to the fixed GTK and GLib stack. Check the age of the whole new graph
and remove the GTK-related exceptions after the updated locks pass the scans.
The old Zbus 5 split crates remain in the macOS and Windows locks through
target-gated plugin dependencies. The Linux client already uses Zbus 6.
Reed-Solomon 6.0 still needs the old LRU crate; its cache keys are vectors of
integers with a non-panicking destructor.

For another low Scorecard Vulnerabilities score, download the run's `scorecard` artifact,
map every advisory ID to **all** scanned manifests, and check the `osv-scanner.toml` beside
each one. Upgrade or remove affected dependencies where possible; add a reasoned local
exception only after reviewing reachability and available fixes. Re-run Scorecard and confirm
the IDs disappear. Dismissing a GitHub alert alone does not change this scan.

The 2026-10-24 [Scorecard run](https://github.com/abbat/dyapp/actions/runs/40079935683)
scored 7.0 with four findings: `RUSTSEC-2026-0387` is the
`crypto-bigint 0.5.5` timing vulnerability pulled in by OpenMLS's
`p256 0.13`/`elliptic-curve 0.13` dependencies. The other three
(`RUSTSEC-2026-0370`, `-0371`, `-0372`) mark the separate `zvariant`,
`zbus_names` and `zvariant_derive` crates as unmaintained; the Linux client
dropped them with `zbus 5`, see
[desktop identity storage](../development/desktop-identity-storage.md#why-the-app-probes-each-credential-provider).
The [OpenMLS provider migration](openmls-curve-migration.md) replaced the dependency chain
containing `crypto-bigint` 0.5.5 and removed the temporary exception for
`RUSTSEC-2026-0387` tracked in [issue #25](https://github.com/abbat/dyapp/issues/25).

**Best Practices badge.** The project's entry on [bestpractices.dev](https://www.bestpractices.dev)
is registered and currently at InProgress level. The maintainer keeps its answers current at
every release; passing level remains a goal.

## Verification checklists

Attachment tests check redacted diagnostics, zeroizing secret fields, and wire and decryption
behavior. MLS round-trip and malformed-state tests exercise snapshot restoration. The secret
inventory names the owning types and temporary buffers.
[Secret inventory](../development/code-quality.md#secret-and-crypto-hygiene).

Practice C2 is adopted for agent-prepared evidence and machine completeness before v0.0.1;
semantic quorum review is a separate post-release gate. [`controls.csv`](controls.csv) has one row
per control: `id`, `scope` (`dyappd` or `apps`), `level`, `title`, then `status` and `evidence`.
Ids are the upstream ones with the revision in the ASVS prefix, and they are never renumbered; a
new revision is a new catalogue. Every row has evidence. An `open` row uses a stable `tracker:`
alias instead of a local bead ID; `python3 -B tests/scripts/check-security-evidence.py --tracker`
requires a matching non-closed bead, while the CI invocation without `--tracker` checks only the
repository data. This keeps CI independent of beads without hiding open controls.

| Scope | Standard | Pinned source | Rows |
|-------|----------|---------------|------|
| `dyappd` | [OWASP ASVS 5.0.0](https://github.com/OWASP/ASVS/releases/tag/v5.0.0_release), levels 1 and 2 | `OWASP_Application_Security_Verification_Standard_5.0.0_en.flat.json` | 64 |
| `apps` | [OWASP MASVS 2.1.0](https://github.com/OWASP/masvs/releases/tag/v2.1.0), all controls | `OWASP_MASVS.yaml` | 24 |

Release asset sha256: ASVS `8201b20eec2908c3380ac600c91c8ba746346fbb808859366abb232027532311`,
MASVS `1175fe92ddb846c327b48f8efbd3fcb0148397cfb1ae0bb5a06f8c169e5e34a8`. ASVS rows sort by id;
the title column is the ASVS section name or the MASVS control statement.

C2 was written against ASVS 4 chapters; in ASVS 5 they map by meaning, not number:

| C2 scope | ASVS 4.0.3 | ASVS 5.0.0 |
|----------|-----------|-----------|
| input | V5 Validation, Sanitization and Encoding | V1 Encoding and Sanitization, V2 Validation and Business Logic |
| communications | V9 Communication | V12 Secure Communication |
| configuration | V14 Configuration | V13 Configuration |

ASVS 5's V5, V9 and V14 (file handling, tokens, data protection) are other topics and are not in
scope. Two sections join beyond C2: V4.2 HTTP message structure validation, because the [metrics
listener](../architecture/bootstrap.md#metrics-listener) parses HTTP itself, and V15.2 dependencies,
which the vulnerability checks below already cover. MASVS 2 has no levels: the level is the
[MASTG](https://github.com/OWASP/mastg) testing profile, pinned to MASTG 2.0.0 profiles L2 and P
(privacy). The RESILIENCE controls are tested under profile R, which is not chosen, so their status
is `out-of-profile`: the code is open, and no secret or protocol guarantee may depend on an
untampered client. Android/iOS mappings are filled; their semantic per-platform review remains a
post-release quorum gate. Run `python3 -B tests/scripts/check-security-evidence.py` in CI or with
`--tracker` locally. Unit tests prove missing statuses, missing cells, unsupported mitigations and
untracked open rows fail.

### Why

The maintainer deferred semantic quorums until after v0.0.1. The release therefore uses truthful
agent-prepared mappings, explicit open follow-ups and A10 approval of accepted risks rather than
claiming a review that did not happen. Two post-v0.0.1 release blockers require the C1 and C2
quorums and removal of these temporary annotations after their findings are resolved.

## Approved mobile activation and baselines

The 2027-01-01 maintainer decisions authorize these planned steps after the current CI is green:
WebPKI with the fixed update origin and CA-managed rotation, without a new trust root; bounded iOS
minimum-version activation through the verified feed, with obsolete cached policy enforced offline
and no new block from invalid or unavailable new policy; and iOS reactions with the approved
six-emoji picker and native accessibility acceptance. No auto-install, custom emoji, double-tap or
second delivery channel is introduced.

The bundled mobile OS baselines are Android 14 (API 34) and iOS 17, subject to vendor
security-support verification before implementation. Review them on every release and at least
quarterly. Supported, outdated and unknown cases fail closed. Android `SECURITY_PATCH` is checked
separately; iOS has no equivalent patch-level contract here. An A10 alternative requires an explicit
residual-risk record rather than silently preserving an older baseline.

## Adaptive swarm defence

[ADR 0041](../decisions/0041-adaptive-swarm-defence.md) and its
[executable evidence](../decisions/0041-adaptive-swarm-defence.md#executable-evidence) define a
node-local defence, not an availability or uniqueness guarantee. Exact model inputs are 12 leading
zero bits, a 25% newcomer query lane (64 slots), 192 established slots, valid-work weights 1–4 for
peers and IP groups, monotonic one-day decay, historical 5 ms per SHA-256 attempt and 500 queries/s.
The deterministic model records 20.48 core-s per solution and 20,480,000 CPU-s per one million
solutions (237.0 CPU-days), 14.8 days on 16 cores and 21.3 minutes on 1,000 such agents. Reserved
capacity models 125 newcomers/s: expected waits including one puzzle are 28.48 seconds at 1,000/s
and 100.48 seconds at 10,000/s. These are model results, not measured service levels.

Scheduler, client and lifecycle fixtures cover seeded repeatability, stockpiled identities,
oscillating valid/invalid history, full-queue recovery, exact-12 config validation, challenge
freshness, cancellation and wall-clock-jump-safe cleanup. A full queue returns retryable
`RATE_LIMITED`; difficulty never exceeds 12 and no newcomer is permanently banned. Android/iOS
resume hooks do not create background probes, and wire schemas are unchanged.

Accepted residuals are stockpiled or aged established identities, distributed solving across many
IP groups, valid-looking dishonest history, and overload that still delays or rejects honest work.
Reserved capacity and bounded weights do not prove an honest node exists, prevent Sybil identities
or produce a permanent global optimum. The closing review must retain the complete matrix rather
than claiming the puzzle makes agents unique or service guaranteed.

## CodeQL triage

Revalidate CodeQL dispositions against `most_recent_instance.commit_sha`. GitHub limits
`dismissed_comment` to 280 characters; retain full evidence in the bead, send exact JSON through
`gh api --input`, and inspect the returned state/reason. Verify workflows and other scanner tools
separately from alert dispositions. For v0.0.1, treat new high and critical Kotlin or Swift
security findings as release blockers until a fix passes CodeQL or the maintainer accepts a
source-backed disposition. This release triage is manual. The `main` ruleset does not require the
Kotlin and Swift job statuses.
Generated UniFFI Kotlin under the root `build/` directory is disposable output, not shipped working
source. The shared CodeQL configuration excludes it. Existing generated-output alerts can be
dismissed as `won't fix` after their path and producer are verified; do not edit the generated file,
disable its query or suppress working source.
For Kotlin CodeQL findings, inspect compiler lowering before changing working source. CodeQL 2.27.5
can label `UInt` constants as `Integer` at `List<UInt>.contains`; Kotlin 2.4.21 actually inserts
`UInt.box-impl`. A small Docker probe with present/absent fields and a deliberately boxed `Int`
negative control distinguishes this false positive from a real container-type mismatch.
Compose also generates class-specific synthetic static `$stable` fields; inherited names are expected
stability metadata, not application-state shadowing. Verify the compiler/runtime contract and source
members before dismissing that finding. Keep individual evidence in the bead; do not disable queries
or add source suppressions for these cases. Python `Protocol` member bodies containing a docstring
and `...` are intentional structural type declarations; trace calls to their real implementations
before classifying an `ineffectual-statement` finding. A protocol stub is not an unfinished runtime
implementation when the caller uses a structurally typed function or module.
Imports under `TYPE_CHECKING` may be required by quoted annotations even without runtime use.
For `unused-import`, trace the annotation alias and verify it with the strict checker before removal;
a positive source check plus a missing-alias negative control distinguishes required typing imports.

## Vulnerability disclosure

Practice C8. [`.github/SECURITY.md`](../../.github/SECURITY.md) asks reporters to use GitHub's
private vulnerability reporting, which is enabled for the repository. A report becomes a
repository security advisory; a vulnerable dependency becomes a Dependabot alert.

**Fix-time SLO.** An alert or advisory is open from its creation until it is fixed, dismissed,
closed or published: at most 48 hours when critical, 7 days when high. Medium and low ones follow
the normal flow. `tests/scripts/vulnerability-slo.py` measures it locally (the CI token cannot read
Dependabot alerts); it needs a `gh` token with security-events access:

```bash
python3 -B tests/scripts/vulnerability-slo.py   # JSON summary; exit 1 lists each breach
```

It also fails when a published or closed repository advisory has no test that names its GHSA or
CVE id (`git grep` over `tests/`, `rust/*/tests`, `rust/*/src` and `tests/fuzz/`). Run it with the
weekly [flow report](../development/flow-metrics.md). Every alert and advisory is also an A8
trigger: the flow report expects a [postmortem](../development/flow-metrics.md#postmortems-a8)
bead within 48 hours, and an SLO breach belongs in it. The fix itself follows the normal flow.
