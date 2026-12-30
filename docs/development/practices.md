# Engineering practices

Catalogue of development practices that dyapp adopts so that AI agents follow established,
measurable rules instead of improvising. Every practice names an external standard, a rule an
agent can execute, a metric with a threshold and a tool. All practices below are **planned**;
when one is adopted, append `(adopted)` to its id and describe it on the page that owns the
check ([code-quality.md](code-quality.md), [linting.md](linting.md), [testing](../testing/README.md), [security](../security/threat-model.md)).

## Human gates

A human is required only for:

- **priorities**: the order of epics (A11 prepares a proposal);
- **UX decisions**: new or disputed UX choices; agents approve routine screen changes against the frozen criteria;
- **releases**: the final go (A10), including approval of accepted risks (C1, C2).

Architecture and security decisions go through a [quorum](quorum.md) instead of a human (A6).

## Scoring

| Scale | 0 | 1 | 2 | 3 |
|---|---|---|---|---|
| **U**, usefulness for dyapp | not applicable, excluded | nice to have | closes a known risk | closes a risk that has occurred or is critical for a messenger |
| **F**, feasibility by agents | impossible, excluded | human needed at each step | agent does, human accepts | fully automatic (CI or script) |
| **C**, cost (agent time, CI minutes, money) | — | ≤ 1 day, CI time +10% or less | several days or a separate nightly job | weeks, recurring manual work or money: **deferred** |

Score = U × F / C. Waves: **W1** score ≥ 4.5; **W2** score 2–4.4, or tied to a later trigger;
**W3** C = 3, deferred.

Automation: `auto` (CI or script), `semi` (agent produces, quorum or check verifies),
`human-gate` (agent prepares, human approves), `human`.

Lifecycle stages: intake, design, implement, verify, release, learn.

## Rules shared by all practices

- **Changed files reach zero baseline.** Whenever a file is changed, eliminate all
  baseline violations attributed to that file, not only those introduced by the
  change. Remove its resolved baseline entries in the same commit. This applies
  to every language and check; retaining or adding allowances does not satisfy
  the rule.
- Beads are internal: bead IDs never appear in docs, code, comments or commit messages (A3).
  External references go to GitHub Issues, `docs/` paths and ADRs. Postmortems (A8) stay in beads;
  only conclusions reach docs or ADRs.
- **CI never touches beads.** It fails with a machine-readable report (JUnit, JSON artifact or
  SARIF in code scanning); the agent turns reports into beads locally (A12). Checks over beads
  (A1, A7) are local scripts.
- A check that cannot run is a failure, never a skip. An external service that fails with a
  network error is retried twice, then the check fails.
- **Adoption is a ratchet.** A practice is adopted as a check that blocks getting worse than the
  current count; reaching its target threshold is separate, small beads. Ratchets store their
  baseline in the repository.
- **CI budget.** The push pipeline takes ≤ 20 minutes wall-clock; heavier runs (full B2, B4
  campaigns, full D2) are nightly. A7 tracks the budget.
- **Escape hatches** are commit trailers or annotations with a reason: `Large-Change:`,
  `Size-Increase:`, `Docs-Unchanged:`, `#[mutants::skip]`, a flaky-test quarantine.
  - *Observed* hatches are applied by the agent and counted in A7; more than 10% of commits in a
    week triggers A8.
  - *Protected* hatches need a closed [quorum](quorum.md): lowering any baseline, `Quorum:
    not-needed`, and any hatch in an A6a trigger path.
  - The A10 checklist lists every hatch used since the previous release.
- **Checks are protected code.** A change that weakens a check (workflows, check scripts,
  baselines, `clippy.toml`, `deny.toml`, allow-lists, the A6a trigger list) is an A6a trigger;
  tightening one is not. A new tool is pinned (action SHA, `cargo install --locked --version`,
  npm lockfile) and installed only in the Docker images.
- **Residual risk.** A quorum may mark a threat-model cell or control (C1, C2) `mitigated` with a
  test or `open` with a bead; it only proposes `accepted`, which a human approves in the A10
  checklist. Message confidentiality (end-to-end encryption, keys) is never `accepted`.
- **Feedback.** Four weeks after adoption the agent reviews each practice from A7 data (defects
  caught, false-positive share, CI minutes, hatches used) and proposes keep, tighten or retire.
  A heuristic check with > 20% of its hits closed by a hatch over four weeks is revised. A retired
  practice moves to [Excluded](#excluded) with its data; retiring a C practice needs a quorum.
  Before W2 starts, U/F/C scores are revised from W1 data and reviewed by a quorum.

## Exception audit inventory

The repository maintainer owns a monthly review of every source below and an
immediate review when its upstream dependency, tool rule or affected code path
changes. This is the source inventory as of 2026-10-24; the first complete
item-by-item audit and recurring reminder are still pending. An audit record
must give the item ID or path, original rationale, current reachability, fix
availability, next trigger or expiry, decision (remove/retain/follow-up), and
evidence. A missing rationale or trigger is work to fix, not implicit approval.

| Source | Extract entries | Initial gap to review |
|---|---|---|
| Rust advisories | `deny.toml` `[advisories].ignore`; `.cargo/audit.toml` duplicates; root, fuzz, Linux and Windows `osv-scanner.toml` | Reasons exist, but most have no explicit revisit date; confirm each dependency path and fixed version in every scanned lockfile. |
| Dependency/version exceptions | `deny.toml` `[bans].skip`; `.github/dependabot.yml` `ignore`; `tests/scripts/check-dependency-age.py` `EXCEPTIONS` | Cargo-deny and Dependabot reasons need a concrete upstream-change trigger; dependency-age entries expire after 14 days by code. |
| Scanner dismissals | `gh api --paginate --method GET repos/abbat/dyapp/code-scanning/alerts -f state=dismissed`; same endpoint under `dependabot/alerts` and `secret-scanning/alerts` | 36 code-scanning and 2 Dependabot dismissals, 0 resolved secret-scanning alerts today. Comments give reasons, but no shared review date; check rule/trace and dependency changes. Keep alert numbers in the audit evidence. |
| Secret-scan suppressions | `.gitleaksignore`, inline `gitleaks:allow` | Exact fingerprints for known false positives and an inline test-vector allowance; check whether each still matches an active finding and is still non-secret. |
| CI escape hatches | `git log --format=%B` for `Large-Change:`, `Size-Increase:`, `Docs-Unchanged:`, `Quorum: not-needed`; `#[mutants::skip]` in Rust sources | Historical commit trailers are immutable evidence, not entries to delete. Review their rationale and whether the underlying ongoing exception remains; check mutation skips for a reason and current applicability. |
| Ratchet budgets and quarantine | `tests/scripts/baselines.toml` (`coverage`, `batches`, `panics`, `mutants`, `flaky`, `size.files`); `tests/scripts/artifact-sizes.json` | `flaky` and `size.files` are empty; coverage, panic, mutation and artifact-size baselines need a fresh measurement before tightening. Never lower a threshold to clear CI. |
| Historical check cutoffs | `tests/scripts/check-repository.py` `BASELINE` and `[batches].base` in `baselines.toml` | Each cutoff must remain an ancestor and its one-time reason must stay documented; investigate any move before accepting it. |
| Lint and dependency-tool suppressions | Rust `#[allow(...)]`, Python `# noqa`, Kotlin `@Suppress`, `detekt.yml`, `.flake8`, `[package.metadata.cargo-shear] ignored`; `biome.jsonc` and `biome-ignore`, `.rumdl.toml`, `.hadolint.yaml` and `# hadolint ignore=`, `proto/buf.yaml` and `buf:lint:ignore` (Biome fails on an unused suppression; hadolint and buf do not) | Some local suppressions lack an adjacent reason or expiry. Distinguish narrow false positives from broad tool configuration before retaining them. |

The GitHub queries above are read-only (`--method GET` is essential when
passing `-f` query fields). Use pagination so the audit includes all alerts.
Do not close or dismiss an alert merely because it appears in this inventory.
The [security assurance record](../security/assurance.md) explains the current
advisory decisions and why the unresolved OpenMLS and Linux backend findings
remain failures.

## A. Agent process and flow

| id | Practice and rule | Stage | Standard | Metric, threshold | Tool | Auto | U/F/C | Wave |
|---|---|---|---|---|---|---|---|---|
| A1 (adopted) | **Definition of Ready.** A task, feature or bug bead has a goal, ≥ 1 verifiable acceptance criterion, the affected docs (or "none") and a verification method before it is claimed | intake | INVEST, Scrum DoR | 100% of claimed beads pass | [`bead-ready.py`](../agents/beads.md#definition-of-ready) over `bd show --json`, run before a claim | auto | 3/3/1 | W1 |
| A2 (adopted) | **Docs change with the code.** A diff that changes a public API, CLI flag, config key or Make target without a change under `docs/` fails | verify | Docs-as-Code | 0 such commits | `docs-sync.py` (heuristic, `Docs-Unchanged:` trailer for false positives) | auto | 3/2/1 | W1 |
| A3 (adopted) | **Commit lint and no tracker leak.** Imperative subject ≤ 72 chars, `Co-Authored-By` trailer; no bead ID (`dyapp-[a-z0-9]{3,4}(\.\d+)*`) in tracked files or commit messages, package names from `Cargo.toml` (such as `dyapp-ffi`) allow-listed | verify | Chris Beams' seven rules | 0 violations on `main` | script or gitlint in CI | auto | 2/3/1 | W1 |
| A4 (adopted) | **Small batches.** A commit changes ≤ 400 lines excluding lockfiles, snapshots and generated code, or carries `Large-Change: <reason>`; the owner merges justified exceptions | implement | Google Eng Practices "Small CLs" | ≤ 10% large commits | required `commit-batches` PR check and `main` ruleset | auto | 2/3/1 | W1 |
| A5 (adopted) | **ADR triggers.** A new direct dependency, new crate, wire-format or storage-schema change carries `ADR: docs/area/page.md#anchor`, `ADR: docs/decisions/...`, or `ADR: none — <reason>` (also accepts `ADR: none - <reason>`) | design | Nygard ADR, MADR | 100% of triggers referenced | [`check-adr.py`](../decisions/README.md#triggers) | auto | 3/3/1 | W1 |
| A6a (adopted) | **Trigger list.** A machine-readable list of trigger paths (cryptography, identity, protocol, storage migrations, `unsafe`, new network surface, and the checks themselves) and a detector that reports which triggers a diff fires | design | NIST SSDF PW.7 | detector covers 100% of listed paths | path list + script | auto | 3/3/1 | W1 |
| A6 (adopted; delivery exception through v0.0.2 publication) | **Quorum triggers.** Record the detector result in the bead. Through publication of v0.0.2, delivery may proceed when the sole finding is a missing quorum. After publication, a change that fires an A6a trigger needs a closed quorum before merge ([temporary policy](../agents/quorum.md#a6-delivery-gate)) | design | two-person rule, NIST SSDF PW.7 | 100% of triggered changes | A6a detector + checklist | semi | 3/2/2 | W2 |
| A7 (adopted) | **Flow metrics.** Weekly report: bead lead time p50/p85, WIP, throughput, red-commit rate on `main`, time to green, revert rate, hatches used, CI minutes, false-positive share per heuristic check. Thresholds: `main` red ≤ 24 h, WIP ≤ 3 per agent | learn | Kanban, DORA (pre-release adaptation) | thresholds in the rule | local script over `bd`, `git log` and `gh run list` | auto | 2/3/1 | W1 |
| A8 (adopted) | **Blameless postmortem.** On `main` red > 24 h, a regression in a release or a security advisory, the agent writes an `analyse` review with action items as beads | learn | Google SRE postmortem | 100% within 48 h | `analyse` + beads, [flow report](flow-metrics.md#postmortems-a8) | auto | 2/3/1 | W1 |
| A9 (adopted) | **Docs and instruction integrity.** No broken links, every file under `docs/` is reachable from the [index](../README.md), `AGENTS.md` ≤ 80 lines | verify | Diátaxis | 0 broken links and orphans | `check-repository.py` (relative links and anchors; external links are not checked) | auto | 2/3/1 | W1 |
| A10 (adopted) | **Release process.** SemVer; the changelog gets one entry naming the released version; checklist (all gates green, one version in every manifest, a release-workflow rehearsal, SBOM, provenance from C9); a human gives the final go | release | SemVer 2.0 | no release without the checklist | checklist script | human-gate | 2/3/1 | W2, before the first release |
| A11 (adopted) | **Priority proposal.** The agent ranks open epics by WSJF (cost of delay / size) and proposes the order; a human approves | intake | WSJF, RICE | refreshed every 2 weeks | script + `bd` | human-gate | 2/2/1 | W2 |
| A12 (adopted) | **CI report import.** A local script reads failing CI jobs (`gh run view --log-failed`) and creates or updates beads without duplicates | learn | — | 100% of failing reports have a bead | [`ci-report-import.py`](../agents/beads.md#ci-failures) + `bd` | auto | 3/3/1 | W1 |

## B. Hidden quality debt

| id | Practice and rule | Stage | Standard | Metric, threshold | Tool | Auto | U/F/C | Wave |
|---|---|---|---|---|---|---|---|---|
| B1 (adopted) | **Coverage ratchet.** Total line coverage never drops below the stored baseline; changed lines are ≥ 80% covered | verify | Google "Code Coverage Best Practices" | total ≥ baseline, diff ≥ 80% | cargo-llvm-cov (lcov) + `tests/scripts/check-coverage.py` | auto | 3/3/1 | W1 |
| B2 (adopted) | **Mutation testing.** cargo-mutants `--in-diff` on every push: 0 missed mutants, exceptions only via `#[mutants::skip]` with a reason. Weekly full run with a mutation-score ratchet | verify | mutation testing (PIT, Stryker) | diff: 0 missed; full ≥ baseline | cargo-mutants ([mutation testing](../testing/README.md#mutation-testing)) | auto | 3/3/2 | W1 |
| B3 (adopted) | **Round-trip properties.** Every wire and storage type has a proptest `decode(encode(x)) == x`; a script finds types without one | implement | property-based testing | 100% of protocol and storage types | proptest + [`check-repository.py`](../testing/README.md#round-trip-properties) | auto | 3/3/1 | W1 |
| B4 (adopted) | **Fuzzing untrusted input.** cargo-fuzz targets for bootstrap protocol frames, message decoding and profile parsing. CI smoke 60 s per target, nightly 1 h; corpus in the repository; a crash becomes a bead and a regression test | verify | OSS-Fuzz, ClusterFuzzLite | 100% of network parsers have a target; 0 open crashes | cargo-fuzz ([fuzzing](../testing/README.md#fuzzing)) | auto | 3/3/2 | W1 |
| B5 (adopted) | **Flaky tests.** nextest with `retries = 2`; a test that passes only on retry is flaky, gets a bead and ≤ 7 days of quarantine. Same for XCUITest and Android UI tests | verify | Google "Flaky Tests" | 0 flaky tests older than 7 days | cargo-nextest (JUnit) + [`check-flaky.py`](../testing/README.md#flaky-tests) | auto | 2/3/1 | W1 |
| B6 (adopted) | **Size budgets.** A source file ≤ 1000 lines; a file over it would need a non-growing budget in `[size.files]` of `tests/scripts/baselines.toml` (none now) | implement | Rust API Guidelines, clippy `too_many_lines` | 0 ratchet violations | `tests/scripts/check-repository.py` | auto | 2/3/1 | W1 |
| B7 (adopted) | **No TODO or FIXME in code.** Debt lives in the tracker; none remain | implement | — | 0 | script + clippy `todo` | auto | 2/3/1 | W1 |
| B8 (adopted) | **No panics across FFI.** clippy `unwrap_used`, `expect_used`, `panic` for non-test code in `ffi`, then `p2p-net`; other crates ratchet the count | implement | Rust API Guidelines C-GOOD-ERR | `ffi`: 0; others ≤ baseline | clippy restriction lints + counter | auto | 3/3/2 | W1 |
| B9 (adopted) | **Documented public API.** `missing_docs` is denied workspace-wide | implement | Rust API Guidelines C-CRATE-DOC | 0 warnings | rustc lint | auto | 2/3/1 | W1 |
| B10 (deferred) | **Performance regression.** Hot paths (crypto, codecs, search) are measured in instructions, not time, so CI noise does not matter | verify | — | ≤ +5% over baseline | iai-callgrind | auto | 2/2/2 | W2 |
| B11 (deferred) | **Deterministic network simulation.** Partitions, delay and loss for `p2p-net` and bootstrap | verify | FoundationDB-style DST | scenarios green | turmoil | auto | 3/2/3 | W3 |

### Why B10 and B11 are deferred

The maintainer excluded both from the v0.0.1 Practices B scope. B10 would add a pinned
Valgrind/iai-callgrind toolchain and new baselines; B11 would add a separate deterministic model
of libp2p/bootstrap. Existing capacity measurements and real-node fault tests remain, but neither
instruction-count regression gates nor systematic delay/loss/partition interleavings are claimed.
The standalone deferred beads retain both options for later evaluation.

## C. Security assurance

The threat model ([threat-model.md](../security/threat-model.md)), [privacy.md](../security/privacy.md)
and [encryption.md](../security/encryption.md) are the starting point.

| id | Practice and rule | Stage | Standard | Metric, threshold | Tool | Auto | U/F/C | Wave |
|---|---|---|---|---|---|---|---|---|
| C1 (adopted; semantic quorum deferred until after v0.0.1) | **Living threat model.** A component × STRIDE and LINDDUN matrix; each cell has a status (mitigated / accepted / open / not-applicable) and evidence (a test or file). A change that fires an A6a trigger updates the model in the same commit | design | STRIDE, LINDDUN, OWASP Threat Modeling | 100% of cells have a status; every mitigated cell links evidence; 0 open cells without a live tracker alias | [`table check script`](../security/threat-model.md#machine-readable-matrix) + post-release quorum | semi | 3/2/2 | W2 |
| C2 (adopted; semantic quorum deferred until after v0.0.1) | **Verification checklists.** MASVS L2 and MASVS-PRIVACY for Android and iOS; applicable ASVS L2 chapters (input, communications, configuration: ASVS 5.0.0 V1, V2, V12, V13, plus V4.2 and V15.2; [catalogue](../security/assurance.md#verification-checklists)) for `dyappd`. Mapping file requirement → status → evidence, agent-filled before v0.0.1 and quorum-reviewed after it | verify | OWASP MASVS, ASVS | 100% of controls have a status and evidence; 0 open controls without a live tracker alias | mapping + completeness script + post-release quorum | semi | 3/2/2 | W2 |
| C3 (adopted) | **OpenSSF Scorecard and Best Practices badge.** Weekly Scorecard run published to code scanning; the badge questionnaire is kept current at every release | verify | OpenSSF Scorecard, OpenSSF Best Practices | Scorecard trend and advisory target of 7.0; badge passing | scorecard-action + bestpractices.dev ([assurance](../security/assurance.md#openssf-scorecard)) | auto | 2/3/1 | W1 |
| C4 (adopted) | **CI hardening.** Static analysis of workflows (template injection, persisted credentials, excessive permissions); top-level `permissions:` in every workflow | verify | SLSA Source, OpenSSF | 0 findings | zizmor (offline audits) + `check-repository.py` (top-level `permissions:`) | auto | 3/3/1 | W1 |
| C5 (adopted) | **Unsafe policy.** `unsafe_code = "forbid"` in every crate except `bootstrap` and `ffi` (uniffi emits `#[no_mangle]`); there `clippy::undocumented_unsafe_blocks` is denied and `// SAFETY:` is required; new `unsafe` is an A6a trigger | implement | Rust Unsafe Code Guidelines | 0 `unsafe` outside the allow-list | rustc + clippy + `check-repository.py` (every crate declares its policy) | auto | 2/3/1 | W1 |
| C6 (adopted) | **Secret and crypto hygiene.** Secrets only in `Zeroizing` or `secrecy` wrappers with a redacting `Debug`; secret comparison only via `subtle::ConstantTimeEq`; banned methods and types in `clippy.toml`; a test that `Debug` of secret types reveals nothing | implement | MASVS-CRYPTO, OWASP Cryptographic Storage | 0 violations | `clippy.toml` disallowed-* + tests ([hygiene](code-quality.md#secret-and-crypto-hygiene)) | auto | 3/3/2 | W1 |
| C7 (adopted) | **Log redaction.** Integration tests capture tracing output and assert no keys, tokens, message content or raw addresses | verify | MASVS-STORAGE-2, OWASP Logging | 0 matches | [`test subscriber + patterns`](../testing/README.md#log-redaction-c7) | auto | 3/2/2 | W2 |
| C8 (adopted) | **Vulnerability disclosure.** `SECURITY.md`, GitHub private vulnerability reporting, fix SLO by alert age (critical ≤ 48 h, high ≤ 7 days); every fix has a regression test referencing its GHSA or CVE. The SLO is measured automatically; a breach triggers A8; the fix follows the normal flow | learn | ISO/IEC 29147, OpenSSF CVD Guide | SLO met | `gh api` + [`vulnerability-slo.py`](../security/assurance.md#vulnerability-disclosure) | auto | 2/3/1 | W1 |
| C9 (adopted) | **Release provenance and signing.** Build attestations; `gh attestation verify` in the A10 checklist | release | SLSA Build L2, then L3 | 100% of Release files and the GHCR image attested; the update feed is excluded | [`attest-build-provenance`](../operations/deployment.md#release-approval-and-checklist) | auto | 3/3/1 | W2, with A10 |
| C10 (adopted) | **Reproducible builds.** Double build of `dyappd` and the Linux binary, hashes compared | verify | reproducible-builds.org | hashes equal | nightly CI script | auto | 2/2/2 | W2 |
| C11 | **Supply-chain audits** with imports from Mozilla and Google | verify | cargo-vet | — | cargo-vet | semi | 2/2/3 | W3 |
| C12 | **Formal verification** of protocol parts built on top of MLS | design | — | — | Tamarin or ProVerif, Kani | semi | 2/1/3 | W3 |
| C13 | **External audit or penetration test** before a public release | release | — | — | — | human | 3/1/3 | W3 |

## D. Product and UX

| id | Practice and rule | Stage | Standard | Metric, threshold | Tool | Auto | U/F/C | Wave |
|---|---|---|---|---|---|---|---|---|
| D1 (adopted) | **i18n from day one.** Every visible string lives in resources (`strings.xml`, `.xcstrings`, a JSON catalogue for desktop) with ICU plurals; UI literals are banned; UI tests also run on a pseudo-locale (Android `en-XA`, Xcode double-length) | implement | Unicode CLDR, ICU MessageFormat | 0 literals, pseudo-locale green | [`check-repository.py`](../testing/ui-testing.md#localized-strings) (Compose, SwiftUI and HTML literals) | auto | 3/3/1 | W1 |
| D2 (desktop and iOS Profile/Settings adopted; Android and iOS Search planned) | **Accessibility.** Desktop prototypes and UI smoke run pinned axe-core with WCAG 2.2 AA rules; prototype findings use a shrink-only baseline ([UI testing](../testing/ui-testing.md#desktop-prototype-screenshots)). [iOS runs XCUITest `performAccessibilityAudit()`](../testing/ui-testing.md#native-ios-accessibility-audits) in Profile and Settings. Android Compose `enableAccessibilityChecks()` and iOS Search remain planned | verify | WCAG 2.2 AA | no new desktop violations; native mobile target: 0 | native audits + axe-core | auto | 3/3/1 | W1 |
| D5 (adopted) | **Size budgets.** APK/AAB, IPA, desktop and `dyappd` binaries ratchet; growth > 5% needs `Size-Increase: <reason>` | verify | Android vitals, Apple app size guidance | ≤ +5% without a reason | CI script | auto | 2/3/1 | W1 |
| D6 (Android/iOS collectors implemented; macOS collector and reviewed baselines planned) | **Cold-start budget.** Measure cold Release launches on Android, iOS and macOS from process start to rendered main-screen readiness | verify | [Cold-start measurement contract](../testing/ui-testing.md#cold-start-measurement-contract-d6) | Median of nine measured launches ≤ 110% of the reviewed same-configuration baseline | Native collectors planned | planned auto | 2/2/2 | W2 |
| D7 | **User journeys as tests.** Every user-facing epic defines 1–3 journeys (such as "send the first message"), each a UI test on every applicable platform; operator and infrastructure epics record an explicit exclusion | verify | JTBD, BDD | 100% of applicable epics | journey inventory + platform UI tests | auto | 3/2/2 | W2 |
| D8 (adopted) | **Shared design tokens.** Colours, spacing and typography in one JSON file, generated for Compose, SwiftUI and CSS | implement | W3C Design Tokens | 0 magic colours or sizes in UI code | [Python standard-library generator](linting.md#design-token-generator) + lint script | auto | 2/2/2 | W2 |
| D9 | **Usability tests with people** | verify | ISO 9241-11, SUS | — | — | human | 3/1/3 | W3 |

Permission and privacy UX (just-in-time permission requests with a rationale) is covered by
MASVS-PRIVACY in C2.

### Why

UI changes follow the frozen review criteria and
[Nielsen heuristics](../design/desktop-heuristics.md): agents review each change, while the
maintainer decides new or disputed UX questions. Visual verification uses source-bound native PNG
evidence where supported and geometry checks. Mandatory per-screen human approval was rejected as a
standing blocker; pixel-reference snapshots were rejected as fragile cross-platform baselines.

## Excluded

| Practice | Reason |
|---|---|
| Scrum sprints, story points, velocity, retrospective ceremonies | No human team; agent capacity is not estimated. Kanban flow metrics (A7) replace them |
| Waterfall phase gates | Conflicts with the iterative bead flow; DoR, DoD and ADRs give the rigour without phases |
| SAFe, PRINCE2 | Coordination overhead for teams that do not exist |
| Pair and mob programming | The quorum is the equivalent |
| loom | No custom synchronisation primitives, only std `Mutex` and atomics |
| miri | The only `unsafe` blocks are libc FFI calls in `bootstrap`, which miri cannot execute; C5 covers them |
| Product telemetry, A/B tests | Contradicts a private messenger |
| Bug bounty | No budget |

## Adoption

Practices are tracked as beads and linked to the applicable release, with the wave as the priority
(W1 → P1, W2 → P2, W3 deferred). At most three practices are in progress at a time. W1 runs in
four groups, each after the previous one:

1. guards: A3, A6a, A9, A12, C4, C5, A2;
2. ratchets: B1, B6, B7, B8, B9, D5, and A7 limited to hatch counters and CI minutes;
3. tests: B3, B5, B2, B4, C6, D1, D2;
4. process: A1, A5, A7 in full, A8, A4, C3, C8.

Native mobile D2 is planned for v0.0.2. D8 is adopted with generated platform values and a
checked literal policy. The D6 Android/iOS collectors await dependency/native CI verification; the
macOS collector and reviewed baselines remain planned for v0.0.2.
D7 is a v0.0.1 readiness check. D9 waits until after the public v0.0.2 release.

Other dependencies between practices:

- A6a before A6 and C1;
- A12 before B4, B5 and A8;
- A7 before A8 and before the four-week reviews;
- A10 before C9; A7, C1 and C2 before A10, so C1 and C2 come before the first release.

Adopting a practice means: the check runs in CI or as a script, a failing case was observed, its id
here is marked `(adopted)`, and the page that owns the check describes it.
