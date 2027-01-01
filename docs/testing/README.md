# Testing Strategy & CI/CD

## Overview

The `strip` fuzz corpus retains `jepg-fix.jpg`, also used by the shared metadata-stripping
regression. It exercises rotated JPEG DC dequantization overflow. The decoder uses the reviewed
upstream revision `fe5bf991dc51b5b8cc4f6b28a96a612a4ce57d65` until a corrected crates.io release
is available; all five workspace roots must keep the override and locks consistent. The Git
source override retains published `zune-core` types shared with `image`. Unknown Git sources stay
denied, and allowed Git dependencies require immutable revision specifications.

Local Make checks retain complete Docker output and print `OK` on success or
`FAIL`/`FIX`/`DETAILS` with the raw-log path on failure. Use `DYAPP_VERBOSE=1` for live output. See
[Docker check output](docker.md#using-the-helper-script) for paths and retention.

The actual `.beads/hooks/pre-push` runs affected checks after the batch policy. Desktop
UI/prototype changes reuse `test_desktop_ui_test.py`, including its counterexample for an
unregistered smoke script. `affected-quality.py` uses `test_affected_quality.py`; docs and every
other area defer full validation to GitHub CI. The hook never runs `make quality`; run it manually
before commit when needed. A failing selected command stops the push with its original exit status;
the beads hook behavior is unchanged.

Multi-layer testing. Rust line coverage is a ratchet: the workspace total never drops below a stored baseline and changed lines are ≥80% covered — see [Coverage policy](#coverage-policy).

iOS UI launch flows are grouped in `LaunchFlows.swift` alongside `LaunchTests.swift`.
Identity-slot recovery tests live in `clients/ios/Tests/IdentitySlotRecoveryTests.swift`.
Shared test fixtures remain test-module helpers; production APIs are unchanged.
Rust tests that need a real database or data directory use `dyapp_test_support::test_dir()` and
keep the returned guard alive for every open file, reopen and fixture use. A fixture that returns
such a resource must also return or store the guard; dropping it removes the directory, including
when the test fails. Do not create parallel `temp_*` helpers or ad hoc paths under `build/` or the
system temporary directory.
Native iOS CI compiles and runs these tests. macOS uses the shared Rust desktop tests.
The iOS chat fixture confirms its owner profile before running proof and publishes the same job ID.
The iOS device-link UI fixture uses the launch process's local node and profile proof thresholds
through approval, installation and review. The review validates the profile produced by the
fixture against those same thresholds. A fresh-slot UI flow finishes device setup directly.
The EN and RU comparison flows seed a real divergent local draft on the installed test slot
and exercise the production field choice, preview, save and resume actions.

## Core and platform test fixtures

- cargo-mutants counts a mutant that makes a loop endless (a hash solver, a retry loop) as
  TIMEOUT, which fails CI. Have the test run such a call in a thread and fail on
  `recv_timeout`, so the mutant counts as caught. A local cargo-mutants baseline build in the
  dev container may die with `rustc interrupted by SIGSEGV` in a random dependency; run it with
  `RUST_MIN_STACK=67108864`. A new untracked file needs `git add -N` to enter the copied tree
  and the `--in-diff` diff.

- libp2p-kad: a node in `Mode::Auto` answers DHT lookups only after
  `swarm.add_external_address`; test nodes must confirm their listen address. Provider addresses
  live only in the running query, so dial providers while it runs. After `close_connection`, wait
  for `ConnectionClosed` before the next query: Kademlia may send it down the closing connection,
  where it is never answered.

unread text. Resolve tray/UI labels only on the detached notification thread: acquiring the tray
lock while a Sessions lease is held can introduce a lock cycle through the main thread.

Sticker manifests may repeat an image hash with different emoji labels. Recent-sticker lookup
must match both hash and emoji within the PackID to preserve the selected fallback/accessibility label.

Seed probes dial TCP and QUIC for a row's port. An unreachable/silent endpoint fixture must
retain both TCP and UDP reservations through completion; dropping an ephemeral listener or
reserving TCP alone lets another parallel test answer the probe.

Timed receive fixtures must use a local wall time consistent with their staged HLC (derive it
from the core timestamp or inject matching clocks). Mixing a live session HLC with a fixed historical
wall time fails skew admission before reaching the behavior under test.
`Store::draft_chat_text` proposes a timestamp without committing clock advancement. A trusted
record-only fixture must choose ordering HLCs explicitly from stored messages; sequential draft
calls or a later wall-clock read do not guarantee a later history position.
Node acceptance keeps ordinary mailbox writes durable until recipient receipts, with slower retries.
Submission tests compare prepared IDs/bytes; `Accepted` does not imply an empty outbox.
Group submission checks that a partial delivery failure followed by reopen and retry preserves the
same prepared bytes and metadata event count instead of drafting a replacement Commit. Invite intake
checks duplicate replay, restart persistence, pending removal after approval and refusal of a
tampered request without pending state.

Importer boundary tests use literal protocol byte limits and assert the specific rejection
stage. Using the production limit in a fixture, or accepting a later digest/decoder failure,
can hide a broken size guard; validate inclusive limits and each independent invalid operand.

When extending private own-device peer state, carry the field value, HLC and MLS-authenticated
sender device key through the atomic store merge and linked-device snapshot. Include its HLC
when advancing the imported clock, validate text at codec/store/import boundaries, and test
reordered equal-clock events and clears. Send private state only through own-device groups;
a contact conversation must never receive it.

## Deterministic tests

For a Compose stale-callback test, retain `applicationClickKey` from the control, not its
`SemanticsActions.OnClick` wrapper. Foundation's wrapper dereferences a Modifier node before calling
the app; invoking it after disposal can fail on a detached node without exercising the app's guard.
Keep the real control click for admission and call the saved application closure only for retirement.

In Python SQLite fixtures, use `with closing(sqlite3.connect(path)) as db, db:` to
close the connection after the transaction. An unclosed connection can emit a Python 3.13
resource warning during another test's stderr capture.

Historical SQLite fixtures store the released schema, version metadata and synthetic
rows in SQL. Reconstruct the database in a disposable directory before calling the
current store opener. Preserve captured binary record values as SQL BLOB literals.
The bootstrap released-schema suite checks for the SQLite file header recursively
under `rust/bootstrap/tests/fixtures` and `rust/client/tests/fixtures`, even when
an entry has a text extension.

A native media fetch holds the `ChatSession` mutex. While a controlled response is paused,
inspect or change durable state through a separate `Store`. Calling another method on the same
session would wait for the fetch that the test is holding open.

For filtered Rust runs, verify that the final result names the expected tests and reports a
nonzero count. When builds share a target cache, also verify the source revision and selected
test inventory. An empty selection calls for checking the filter and build inputs.

These rules apply to every new or modified test:

- Make results reproducible with controlled inputs, fixtures and clocks when timing is involved.
  Rate-limit fixtures inject the same clock into the service and independent peer limiter; sign
  fixture metadata and start jobs on that clock too. Exhaustion must not expire while unrelated
  setup (such as swarm construction) runs against real time. The external-write admission
  matrix freezes the shared service clock while checking every variant against the filled byte
  window; its temporary stores remain owned until all assertions finish.
  Set the process-global node-ID PoW requirement explicitly in every protocol fixture using
  no-PoW nodes; dependency crates do not inherit the integration test's `cfg(test)`, and parallel
  tests cannot rely on another fixture changing that global. The native linked-device fixture
  initializes this explicitly before creating clients; a mismatch rejects replica candidates and
  can look like an unrelated mailbox `NotFound` error.
- Advance steps on actual completion callbacks, readiness signals or state transitions. The iOS
  withdrawal test waits for the draft-saved status before toggling publication consent, since
  saving resets both confirmation switches. Register
  listeners before triggering the action. Do not use `sleep`, arbitrary delays, extra retries or
  larger timeouts to hide races; add an observable readiness signal when one is missing.
- A deadline bounds failure; its expiry must never mean success or readiness. Give each step or
  transition a fresh deadline, cancel it on success, and reset it only on verified progress.
  When a coordinator releases multiple workers, it owns readiness/completion deadlines. Close the
  release channels on failure instead of adding competing worker timers that can expire before
  the coordinator's phase budget.
  Remove listeners, observers and pending timers on every exit, including failure.
- For UI actions, await the relevant layout, resource or transition completion and then read current
  element bounds. Calculate coordinates and relative offsets from those bounds; avoid fixed screen
  coordinates and stale measurements captured before scrolling, resizing or reflow.
- Prefer semantic controls and explicit application state over incidental size, color or animation
  properties. If a visual or timing property is the contract under test, control its environment
  explicitly and keep unrelated properties out of the readiness condition.
  Keep load completion distinct from control enablement: a completed read can legitimately leave
  a control disabled. Expose the completed model state when permission or editability differs.
- Android tests that retain a click across recomposition or disposal use `applicationClickKey`
  for the exact callback passed to the control. Foundation's `SemanticsActions.OnClick` wrapper
  reads its modifier node before calling application code: a detached node can throw, and a
  disabled node can mask the admission guard under test. Ordinary attached UI clicks still use
  the standard semantic action.
- In forbidden-call tests, observe the attempted call before any callback assertion or thrown error
  and assert its count/result outside the application pipeline. If the application catches callback
  failures, `error("unexpected")` alone cannot prove that the callback was never invoked.
- Cover meaningful failure and cancellation paths. Explain any unavoidable dependence on external
  timing and bound it with a diagnostic deadline rather than a guessed wait.

The desktop contrast auditor hides covered sibling paint along the entire ancestor path of an
opaque, untextured modal, preserving layout and the modal subtree. It restores original inline
visibility, focus and scroll positions after the audit. Its nested, scrolling modal calibration
checks both readable and deliberately low-contrast text over different backing surfaces;
incomplete contrast results remain failures.

## Test Layers

### 1. Unit Tests (In Each Crate)

Located in `#[cfg(test)]` modules within each crate.

**Identity** (rust/identity)

- SignedRecord: sign/verify, tampered payload, foreign key, short key
- Identity: secret key round trip keeps the Peer ID

**Profile** (rust/profile)

- Highest valid version wins; a tombstone supersedes and carries no fields but the proof of work
- Proof of work: pinned Argon2id output, `solve` round-trips and resumes
- Rejects a bad signature or invalid content

**P2P Network** (rust/p2p-net)

- A client dials a server over QUIC loopback and adds it to its Kademlia routing table

**Messaging** (rust/messaging)

- Message: lifecycle (Pending→Sent→Delivered→Read), encryption flags
- MLS: roundtrip, tampered, replayed and foreign messages, single-use Welcome, forged
  certificates, revoked devices, suite and lifetime checks, commits, exporter,
  restart from sealed state, wrong key and tampered seal
- HybridClock: wall-clock tracking, counter on a stalled or backward clock, observe, skew
  rejection, peer-ID tie-break

**Video** (rust/video)

- VideoSession: state machine (Idle→OfferCreated→Connected), SDP generation
- ICECandidate: type detection (host/srflx/relay), priority ranking
- CodecNegotiation: agreement algorithm, no agreement without a common codec

**Client** (rust/client)

- Sufficient-node selection: per-address fault isolation and recovery, per-node/group caps, cold/undersized pools, slow/hard/invalid outcomes,
  probation, address scoping, comparative utility, rolling-cost challengers, fair seeded exploration,
  false recovery, suspend/resume and bounded-registry eviction. Adaptive tests include work-to-rule
  and evolved strike/recovery schedules; no-honest-candidate and ring-churn cases assert residual
  limits instead of claiming recovery. Confidence, degraded/zero-yield/open-circuit guards assert
  production weights directly; the exploration test distinguishes undersized from exactly full pools.
  `tests/test_client_selection_calls.py` rejects direct native profile/media reads and per-operation
  score contexts, and covers adoption/revocation fallback readbacks. Load-puzzle fixtures cover
  current/previous/future/stale/oversized challenges, 0/13-bit refusal, nonce replay, cancellation
  and a repeated `PUZZLE` response without an unbounded solver or retry loop. The adaptive-swarm
  matrix additionally checks seeded schedule repeatability, stockpiled identities, oscillating
  valid/invalid history, bounded-lane recovery and repeated puzzle hysteresis. `search-model.py`
  asserts the finite one-million-solution cost and 1,000/10,000 newcomer-wait model without
  presenting it as an availability measurement. Lifecycle fixtures prove wall-clock-jump-safe
  cleanup, valid query flow, retryable overload recovery, per-group fairness, exact-12 config
  validation and Android/iOS resume hooks without background probes or wire-schema changes.

**Bootstrap** (rust/bootstrap)

- Mailbox: envelope once per id, size limits, fetch with challenge, ack, replay and forgery rejected, TTL
- Signed profile: version ordering (stale → error), tombstone kept and hidden from the list
- Replication: encode/decode, zero-parity factor 1, malformed shard lengths, single+multiple
  shard failures, fault tolerance
- RateLimiter: per-peer limits, active peer tracking; manual clocks cover wall-second windows,
  monotonic quota refill and ban boundaries without sleeps. The loopback protocol test reopens
  the same store and confirms that a client's spent request quota refills at its original deadline.
- Bootstrap production code reads wall and monotonic time through `clock.rs`; manual-clock tests
  cover signed-time skew, profile TTL and tombstone retention, and hourly repair schedules
- Seed transport tests wait for the native listener callback on an ephemeral port, with a
  five-second readiness deadline and a fresh five-second deadline for each pinned-key handshake.
- A node-run regression waits for the production `listening` trace and checks that it reports
  the bound TCP port. Desktop smoke reads that same trace to detect fixture-node readiness.
- Media billing checks payload and framing charges in separate upload and reply windows, so
  test assertions do not depend on a wall-clock second boundary. Its per-peer quota assertions
  use a test-only fixed clock, so a loaded CI host cannot refill the quota between calls.

**FFI** (rust/ffi)

- VideoSession wrapper: async bridging, state management
- Type conversions: Rust → Swift/Kotlin/C

**Run:** `cargo test --workspace`

### 2. Integration Tests

Located in `tests/integration_tests.rs`.

Multi-peer scenario testing:

- **Video session**: offer/answer, ICE gathering, codec negotiation
- **Reputation**: peer tracking, trust scoring
- **Bootstrap**: replication fault tolerance; the node protocol end to end is in
  `rust/bootstrap/tests/protocol.rs` and the three-node
  `tests/scripts/network-test.py`. Its local Docker run checks that later ranged reads use the
  assembled media cache after the holder loses its shard metadata. See
  [bootstrap testing](../architecture/bootstrap.md#testing) and the
  [acceptance list](bootstrap-acceptance.md).
- **Rate limiting**: per-peer governors, active peer tracking
- **Relaying**: a loopback `dyappd` with roles `store` and `relay`; two peers without direct
  listeners reserve slots, one dials the other by peer ID alone and gets an answer over the
  circuit, and the relay's Kademlia hands out no circuit address
- **Hybrid logical clock**: causality preservation and the same order on every peer
- **Codec negotiation**: agreement algorithm with remote offers

**Run:** `cargo test --test integration_tests`

#### Log redaction (C7)

`rust/bootstrap/src/node/tests/log_redaction.rs` captures real tracing output from deny-list,
external-address and peer-ban events. It asserts that event names and counters remain while peer
IDs, IP groups, addresses and key/token/message canaries do not appear. A deliberately leaking
fixture proves the assertion fails. The node and p2p logs retain no explicit peer/address fields;
errors and operator commands remain separate output contracts.

Run with `cargo test -p dyapp-bootstrap
tracing_events_redact_identifiers_addresses_and_sensitive_canaries`.

### 3. Property-Based Tests

Implemented with the existing bootstrap `proptest` dev-dependency, with 64 cases per
property:

- `config.rs`: nested assignment preserves the value and unrelated fields; file <
  environment < CLI precedence; string CLI values remain literal; section collisions and
  unknown options fail; media shard thresholds follow the documented range.
- `rust/bootstrap/tests/properties.rs`: SignedRecord protobuf round-trips preserve payload and
  signature bytes, signatures stay bound to their domain, and an altered payload fails
  verification; every wire and storage type round-trips (below).

Boundary cases (including zero, the threshold endpoints and integer extremes) are selected
explicitly rather than relying on random generation to discover them. Fixed-case unit tests
remain useful for specific regressions. These generated checks sample inputs; they are not
proofs for the entire input space. Round-trips do not establish compatibility with an older
encoder; historical wire fixtures serve that separate purpose. Fuzzing below complements these
properties with coverage-guided malformed inputs.

**Run:** `make test` includes all properties. For a focused run, use
`cargo test -p dyapp-bootstrap --locked prop_` (configuration) or `--test properties` (wire
and storage types) inside the prepared dev container.
Raise the configured case count for a larger experiment. Failures print the minimal input and seed;
regression seeds are saved under `build/tmp/dyapp-{config,wire,json}-proptest-regressions.txt`.
Preserve a failing seed or turn its minimized input into a fixed regression before discarding
a container; these temporary files are not committed automatically.

#### Round-trip properties

Every `message` and `enum` in `proto/*.proto` and every Rust type deriving both `Serialize` and
`Deserialize` has a property in `rust/bootstrap/tests/properties.rs`: protobuf messages satisfy
`decode(encode(x)) == x`, protobuf enums map back from their number and schema name, serde types
survive a JSON round trip (compared by `Debug`). Values come from `proptest_derive::Arbitrary`,
which the `proptest` feature of identity, profile, p2p-net, messaging and video derives; only the
bootstrap dev-dependencies enable it, so release builds do not contain it.
`tests/scripts/check-repository.py` (`make quality`) fails when a type has no property line
(`name: Type` inside a round-trip macro). The operator-written `rust/bootstrap/src/config.rs`
types are exempt; the configuration tests above cover them.

### 4. Compatibility Fixtures

`rust/bootstrap/tests/compatibility.rs` protects selected v1 contracts using committed
fixtures in `rust/bootstrap/tests/fixtures/` and the existing prost/serde_json dependencies:

- A signed profile with a fixed public test key: old protobuf bytes decode and verify;
  the current producer emits the same payload, signature and record bytes. Domain changes
  are detected even when current sign/verify round-trips still pass.
- A Message JSON baseline with Unicode, a newline, the maximum clock timestamp, status
  and optional byte arrays: legacy fields decode correctly and current output matches.
- Two selected operator diagnostics: an unknown config option and an invalid deny entry.
  The CLI test uses isolated temporary storage and clears inherited configuration/backtrace
  settings. Dynamic paths, timestamps and incidental messages are not snapshotted.
- Real-binary CLI tests check Russian and English operator diagnostics and deny-list confirmations,
  while the `status` field names and values remain stable across locales. Client argument tests
  also check translated errors and the current default port in address guidance. Their shared
  assertion helper executes every table row in both locales, including the media size boundary
  and flood argument parser; fixture extraction must retain all rows and the address hint check.
  Config-loading
  tests cover localized option, seed, TURN, removed-key, startup validation and node-key guidance
  with stable English diagnostics and without replacing existing node data or a malformed network marker.
  Real-binary EN/RU checks cover missing config files and TOML syntax errors; the latter must
  retain file and position without echoing a secret on the invalid line. Type and TURN-secret-file
  errors are also checked in both locales; a type canary must stay out of stderr.

`make test` runs these checks. Review fixture diffs as changes to an external contract;
never auto-update a baseline just to make a failed check pass. For an intentional format
migration, add a versioned fixture and test the required legacy decoding behavior, explaining
the compatibility impact in the change. These fixtures capture a small baseline, not every
wire type or every old release. Generated properties complement them by covering more values.

No snapshot CLI is needed for these three fixtures. Consider a framework only if fixture
volume makes manual review and loading costly.

### 5. Fuzz Testing

See [Fuzzing](#fuzzing).

## CI/CD Pipeline

The workflows are described from the YAML in [CI matrix](../development/ci-matrix.md) (entry
point, platform jobs, other workflows) and [CI base](../development/ci-base.md) (Rust core
pipeline). In short:

- `ci.yml` runs:
  - the Rust core in Docker (quality, build, tests, coverage, `cargo deny`, two-peer network test);
  - Linux and Android shell apps in Docker;
  - iOS and macOS on macos-15;
  - Windows on windows-2022;
  - an aggregate check, **required**.
- The platform apps do not link the Rust core yet.
- codeql, security (cargo audit + SBOM) and python lint are separate workflows. A manual CodeQL
  dispatch with `seeded=true` validates Kotlin and Swift findings against isolated uncommitted
  vulnerable inputs, then checks their query IDs and paths in the generated SARIF.
  The Kotlin fixture follows the normal Detekt rules during the traced build.
- `linux-package-acceptance.yml` runs `make deb image` and the Ubuntu desktop tarball smoke
  for package and bootstrap PRs, on a schedule, and on demand before tagging.
- `release.yml` builds the Linux artifacts with `make deb-build image-build`. A `vX.Y.Z` tag
  publishes them with build provenance ([ADR 0020](../decisions/0020-dyappd-release-channels.md)).

### Required Status Checks

The `required` summary checks out the same source and runs `check-ci-results.py`.
It requires core, Docker, Linux, Apple, Windows and prototype selection/results,
rejects empty or missing inventories, and treats skipped/cancelled results as
failures. The prototype matrix alone may be skipped when its successful selector
explicitly reports no relevant changes. Its
concise output names only failed/missing jobs; the raw frontend log is archived
as `summary-check-output`.

**Not established.** Branch protection is not stored in the repository, and nobody has
confirmed which checks GitHub requires before merge. `required` is designed as the
single aggregate gate for `ci.yml`. A failing check fails its workflow run, but this
documentation does not promise that a PR is blocked. See
[ci-matrix.md](../development/ci-matrix.md#required-checks).

## Flaky tests

Practice B5. `tests/scripts/rust-check.sh` steps `test` and `cov-test` run the workspace tests with
cargo-nextest 0.9.148 (pinned in `tools/docker/Dockerfile.dev` and `ci-base.yml`), then the doctests
with `cargo test --doc`, which nextest does not run. `.config/nextest.toml` retries a failed test
twice and writes a JUnit report to `build/nextest/default/junit.xml` (`[store]`, so the coverage
build in `build/llvm-cov-target` writes it there too). A test that fails all
three attempts fails the step. XCUITest and Android UI tests retry the same way; see
[ui-testing.md](ui-testing.md#what-is-tested). The primary Android first attempt also checks every
expected source `class#method` against the report. `@Ignore` and the finite `notClass` inventory
are excluded, while retries and separate phases retain their existing result/count checks.

A test that passes only on a retry is flaky. `tests/scripts/check-flaky.py` reads the report and fails
the step when a flaky test is not in `[flaky]` of `tests/scripts/baselines.toml`, or when an entry
there is older than 7 days. The CI failure becomes a bead through the
[CI report import](../agents/beads.md#ci-failures). Quarantine the test with its JUnit
`classname name` (XCUITest: `suite name`; Android UI: `class method`) and the day it was found,
as a TOML date:

```toml
[flaky]
"dyapp-bootstrap::properties signed_record" = 2026-10-19
```

Within 7 days, fix the test and remove the entry; an expired entry fails `make test`, CI and the
Python suite in `make quality`, even when the test no longer flakes. The bootstrap media-inventory
budget test is temporarily quarantined from 2026-11-01 after it passed only on retry; its
wall-clock traffic-window assertion needs investigation before removing the entry.
For traffic assertions, first cause a protocol request and wait for its response: the
`dyappd status` health/metrics scrape is not itself counted in `requests_total`.

## Mutation testing

Practice B2, with cargo-mutants 27.1.0 (pinned in `tools/docker/Dockerfile.dev`, `ci-base.yml` and
`mutants.yml`; settings in `.cargo/mutants.toml`). `test_tool = "nextest"` gives every protocol test
its own process: cargo-test's shared threads made the unmutated baseline fail on global test state.
Native protocol tests that simulate connection refusal use a distinct network name for the
refusing seed, so the existing discovery cache cannot route the request to the previous node.
Nextest does not run doctests, so the ordinary CI `cargo test --doc` step remains mandatory. A
mutant is a small change to the code, such as
`<` turned into `<=` or a function body replaced by a default value; a test should then fail.

**Changed code, every push.** `make mutants` (`rust-check.sh mutants`, CI job
[`mutants`](../development/ci-base.md#mutants--mutants)) diffs the Rust files against
`MUTANTS_BASE` (the push or PR base in CI; `origin/main` locally, for a new branch and after a
forced push) and runs
`cargo mutants --in-diff` on a copy of the tracked files. Every mutant in a changed region must be
caught: a missed one fails the step with its location and mutation. On Linux the changed-code
and full runs filter four mutations in the Windows-only media rename and four return substitutions
in the Windows-only free-space query because cargo-mutants enumerates that code even though Linux
test processes cannot execute it. Native Windows tests cover the media behavior, free-space path
errors and caller-available quota result. The Unix directory sync with its error propagation remains covered. A typical failure looks like this:

```text
MISSED   rust/messaging/src/mls.rs:79:5: replace verify_member -> Result<String, Error> with Ok(String::new())
```

After a fix lands, recheck the original push's Rust mutations with
`gh workflow run ci-base.yml --ref main -f mutation_base=BASE_SHA`. The manual run requires
an exact earlier ancestor with a nonempty Rust diff and retains both commit SHAs in
`mutants-diff`. Push and pull request runs still use their event base.

Locally, run it after committing and before pushing, since it diffs against `origin/main`. Each
mutant rebuilds the package and runs its tests (about a minute in `dyapp-bootstrap`). Changes to
test code alone produce no mutants. Platform JNI/UI tests do not run in cargo-mutants' Rust
package test command: exported contract values also need an independent expectation in their
own crate's tests, rather than comparison only with the constant that implements them.
Receiver receipt regressions also belong in `dyapp-client`: drive the real retained installer after
a controlled received-record handoff and check success, failure and interrupted outcomes there.
Mailbox integration in `dyapp-bootstrap` supplements those tests but does not replace them in
the mutation command's package scope. The search provider tests in `dyapp-client` also exercise
lookup and dial diagnostics, the bounded entry fallback, and peer and Info role admission.
A local Kademlia test delivers the previous lookup's completion while a new query is pending
and verifies that only the matching completion can finish it.
The named-network end-to-end search remains in `dyapp-bootstrap`.

**Exceptions.** Fix a missed mutant with a test. When a mutant cannot be caught, for example
because it makes the code hang, mark the item `#[mutants::skip]` (or narrower,
`#[mutants::exclude_re("...")]`) with a `//` reason on the same line or the line above; the crate
then needs a regular dependency on the `mutants` crate. `check-repository.py` rejects a mutants
attribute without a reason. `exclude_re` in `.cargo/mutants.toml` skips the `Session` methods that
need a live node: `rust/bootstrap/tests/protocol` covers them, while cargo-mutants normally tests a
mutant with its own package's tests. Direct client tests cover attachment refusal and own-group
invalidation. In isolated run 51925072297 on source 9e99e3dc, the protocol baseline took 273 seconds
and 17 of 113 candidates finished in 1802 seconds with two workers, exceeding the one-hour ceiling
for a full pass. The exclusion is retained with that measured cost and reviewed by 2027-03-26
([#26](https://github.com/abbat/dyapp/issues/26)).

**Full run, weekly.** `.github/workflows/mutants.yml` (Sundays 05:23 UTC, or manually) tests all
mutants in 69 jobs with at most four shards running concurrently and two workers per shard.
Round-robin shards 31, 54, 55, 57 and 58 repeatedly failed and each now runs as two jobs.
For each split shard, the two residues modulo 128 cover exactly its original residue modulo 64
and reduce the work lost when a runner stops. The score job requires a report from every planned job.
Each `outcomes.json` must record a successful unmutated baseline and a terminal `end_time`.
The score is caught and
timed-out mutants over all viable ones. It must not drop
below `[mutants] score` in `tests/scripts/baselines.toml`, and the job asks to raise the value when the
score is 0.5 points above it. The first full run (2026-10-19) scored 72.2%: 614 of 2205 viable
mutants were missed, most of them in `node.rs`, `service.rs` and the client now in `bin/dyappd/client.rs`.

The check also fails when every mutant of a package is unviable. cargo-mutants builds each package
alone (`cargo test --package <name> --all-features`), so a crate's `proptest` feature must forward
the `proptest` feature of each workspace crate whose types it derives `Arbitrary` over. Until
2026-10-24 `dyapp-profile` did not, so its 76 mutants never ran. The mutation configuration
excludes four generated returns in the test-directory helper that Rust rejects with E0277 because
`Path` and `TestDir` have no `Default` implementation. The package check still applies to any other
mutation in that helper.

**Security invariants.** The weekly check also fails on any missed mutant in the functions listed
under `[mutants.invariants]` in `tests/scripts/baselines.toml`: identity signing and verification,
profile validation, MLS membership and Welcome handling, media authorization and storage, and all
of `media_repair.rs`. There is no accepted-survivor list. Kill a new survivor with a test, or remove
the code that makes it equivalent. A scope entry that matches no mutant also fails the check, so a
rename cannot silently drop a function from the gate. This adds no CI time, because the full run
already tests these mutants. To check a change locally, run cargo-mutants with `-f <file>` and
`-F '<regex>'` from that table on a copy of the tree, as `rust-check.sh mutants` does.

## Sticker WebP checks

Core unit tests cover header limits and actual first-frame decoding: RGB/RGBA,
transparent rejection, first-frame animation behavior, corrupt compressed content,
and the 512-pixel output boundary. A 54-byte lossy VP8 vector and its expected RGBA
were generated independently with libwebp 1.5.0; encoder parameters are in the test.
The fuzz corpus also retains an animation whose first VP8 frame has only its header;
its RIFF/frame lengths remain valid. A core regression requires successful container checks
followed by actual decoder rejection, covering corrupt animation beyond the header guard.
These small vectors do not establish representative CPU/memory or release-size cost.
Scheduled fuzz run 45385347498 completed `fuzz - sticker_webp` successfully and retained
`fuzz-sticker_webp`; keep retaining nightly corpus/crash artifacts for later regressions.

`rust/client/examples/sticker_webp_measurement.rs` generates deterministic, nonuniform
512x512 static and 30-frame/3,000 ms animated inputs within the 256 KiB bound. Its
`generate`, `baseline` and `decode` modes exercise the production `first_frame` decoder;
`tests/scripts/sticker-webp-measure.py` runs generation separately, repeats read-only
baseline and decode processes, and records input bytes/frames/duration, internal decode
wall time, process wall/user/system CPU and peak RSS in JSON. The scheduled
`release-sizes` job `sticker WebP measurements` uploads these reports and fixtures as
`sticker-webp-metrics`; a green run on the change remains required. To reproduce it:

```sh
cargo build --release -p dyapp-client --example sticker_webp_measurement --locked
python3 -B tests/scripts/sticker-webp-measure.py \
  --binary build/release/examples/sticker_webp_measurement \
  --work-dir build/sticker-webp-measurement \
  --report build/sticker-webp-measurements.json
```

Peak RSS is process-wide and includes allocator retention; subtracting the same-binary
baseline does not turn it into a decoder allocation bound. Shared-runner CPU/wall values
are measurements, not latency budgets. Only the first frame is decoded, so these numbers
say nothing about animated playback or later-frame decoding.

## Fuzzing

Practice B4, with cargo-fuzz 0.13.2 and libfuzzer-sys (pinned in `tools/docker/Dockerfile.dev`,
`ci-base.yml` and `fuzz.yml`). `tests/fuzz/` is its own Cargo workspace with its own `Cargo.lock`; it
builds on the pinned stable toolchain because the targets run without a sanitizer (`-s none`):
safe Rust needs no AddressSanitizer, and panics, overflows (debug assertions and overflow checks are
explicitly enabled in `tests/fuzz/Cargo.toml`; the shared target module asserts debug assertions at
compile time), hangs and memory blow-ups still fail. `quircs` is pinned only in this test workspace;
production clients keep their existing decoder dependencies. The safety QR frame target
mirrors the desktop scanner's fail-closed handling of decoder panics and checks any single
successfully decoded payload outside that boundary.

Most targets feed one request handler of a bootstrap node, the code that parses what any peer
sends. `tests/fuzz/src/lib.rs` opens one node with the media and search roles in a temporary directory,
with no request, byte or ban limits, so inputs reach the parsers instead of the rate limiter. The
client targets feed what a client reads from other people.

| Target | Handler | Input |
|--------|---------|-------|
| `node` | `Service::node` | `NodeRequest` (`/dyapp/node`) |
| `profile` | `Service::profile`, `dyapp_profile::verify` | `ProfileRequest` (`/dyapp/profile`) |
| `mailbox` | `Service::mailbox` | `MailboxRequest` (`/dyapp/mailbox`), envelopes included |
| `keypackage` | `Service::keypackage` | `KeyPackageRequest` (`/dyapp/keypackage`): publish, fetch and node replication |
| `client_replies` | `Envelope::decode`, `search_results::check` | `MailboxResponse` envelopes and `SearchResponse` signed profiles from an untrusted node |
| `client_group_replies` | `Node::fetch_key_package`, `Node::fetch_group` | valid, malformed, wrong-device/topic and non-advancing-cursor `KeyPackageResponse`/`MailboxResponse` fixtures from an untrusted node |
| `deny_reply` | `deny::verify` | `NodeResponse` deny-list records from another bootstrap node |
| `media_reply` | `MediaManifestExt`, `SignedRecord::verify` | `MediaResponse` inventory manifests, shard data, ownership records and catch-up progress |
| `media` | `Service::media` | `MediaRequest` (`/dyapp/media`) |
| `replication` | `Service::media`, `Service::store_media`, `Service::store_shard`, `Service::media_inventory` | node-to-node `MediaRequest`: replica, shard, inventory and keep catch-up input |
| `catch_up` | `catch_up::on_digest`, `catch_up::on_inventory` | `DigestResponse` and `InventoryResponse` from another search node |
| `mailbox_replica` | `Service::mailbox` | node-to-node `MailboxRequest`: replicated envelopes and inventory ids |
| `search` | `Service::search` | `SearchRequest` (`/dyapp/search`) |
| `inventory` | `Service::search_inventory` | `InventoryRequest` (`/dyapp/inventory`), from a search peer |
| `digest` | `Service::search_digest` | `DigestRequest` (`/dyapp/digest`), from a search peer |
| `gossip` | `Service::search_gossip` | gossip bytes |
| `mls` | `mls::group_of`, `Device::create_group`, `Device::join`, `Group::process` | a KeyPackage, Welcome or group message, by the first byte |
| `chat_body` | `chat::unpad`, `Body::decode` | decrypted MLS application plaintext and every chat-body variant from a contact |
| `reaction_body` | `chat::reaction::Reaction::{decode,encode}` | canonical tag-17 operations, bounded fields and exact re-encoding; `seeds/reaction_body.hex` is copied into the build corpus and decoded by the target while other inputs stay raw |
| `profile_link` | `profile_link::parse_profile_link` | arbitrary bytes and UTF-8 pasted as one profile link |
| `profile_link` | `profile_link::parse_profile_link` | arbitrary bytes and UTF-8 pasted as one profile link |
| `safety_qr` | `safety::qr_matches_peer_ids`, `quircs::Quirc` | a safety payload or a bounded grayscale QR frame, selected by the first byte; `overflow-alignment.bin` is the saved upstream alignment-overflow regression |
| `sframe` | `sframe::Receiver::decrypt` | an SFrame video frame; the first byte is the metadata length |
| `sdp` | `RTCSessionDescription::answer`, `unmarshal_candidate` (rtc) | a call peer's SDP answer or ICE candidate |
| `preview` | `dyapp_ffi::check_preview` | a preview or profile thumbnail; seeds include small JPEGs, saved OOM inputs and the malformed JPEG that exposed a `zune-jpeg` AVX2 panic |
| `photo_prepare` | `dyapp_ffi::prepare_photo_pixels` | decoded RGBA bytes, dimensions and profile/chat purpose; dimension and pixel-length checks precede image allocation |
| `strip` | `dyapp_ffi::strip_metadata` | JPEG/PNG metadata stripping and oriented JPEG decoding with 64 MiB input/output and 64-megapixel decode limits |
| `sticker_tar` | `sticker_tar::read` | bounded uncompressed sticker TAR; GNU tar seed |
| `sticker_webp` | `sticker_webp::decode::first_frame` | WebP container and first frame; bounded RGBA/alpha checks, with caught decoder panics promoted to saved fuzz failures |

The first input byte decides whether the signed records in the request are signed again by a fixed
key; its low bits pick the signature domain. The keypackage target instead always uses
`Domain::KeyPackage` when re-signing, leaving the existing targets' domain selection unchanged, and
routes replica puts through the node peer. Client search replies, deny-list replies and media
ownership records also re-sign only with their fixed protocol domains. A random signature never
verifies, so without this the payload parsers behind the signature check would stay out of reach. Fetch and ack requests still
stop at the nonce, which each input cannot know. A random MLS signature never verifies either,
so `mls` reaches the TLS decoders and signature checks but not the content behind them.

The `safety_qr` selector chooses raw payload verification or a grayscale frame. Frame inputs carry
little-endian 16-bit width and height, with the same 768-pixel side cap as the desktop scanner.
Mailbox pushes have no target yet (planned). The reply targets do not expose private network state
machines; their deterministic unit and integration tests remain the behavioral coverage.
`replication` calls replica, shard and inventory handlers directly because
`Service::media` denies node-to-node variants to ordinary peers. Keep catch-up goes through
`Service::media`; it and `mailbox_replica` use a separate libp2p node peer to pass the trust check.

`check-repository.py` requires a target for every `pub fn` of `Service` in
`rust/bootstrap/src/service.rs` and its `mailbox.rs`, `keypackages.rs`, `media.rs` and `search.rs` modules that takes a `request: …Request` or `data: &[u8]`: it looks for
`SERVICE.<name>(` in `tests/fuzz/fuzz_targets/`.

**Runs.** `make fuzz` (`rust-check.sh fuzz`) runs each target (`FUZZ_TARGETS`, default all) for
`FUZZ_SECONDS` (default 60): CI job [`fuzz`](../development/ci-base.md#fuzz--fuzz) on every push,
and `.github/workflows/fuzz.yml` for an hour per target every night. The nightly matrix must
match every `[[bin]]` target declared in `tests/fuzz/Cargo.toml`; `tests/test_fuzz.py` rejects
an omitted, extra or duplicate entry. The nightly build job compiles all binaries once,
caches the `tests/fuzz` workspace against `build/fuzz`, and publishes an archive preserving
executable permissions. Each matrix job extracts its binary from that archive and runs it against
the source corpus from the same commit. This avoids recompiling shared dependencies on each runner.
Push CI also caches `build/fuzz` and builds its targets in the job that runs them. The script passes
`--fuzz-dir .` from `tests/fuzz/` so cargo-fuzz opens that workspace. An explicit `FUZZ_TARGETS`
builds only those targets in local or push runs. A failed discovery or empty/whitespace selection
fails the stage rather than reporting an empty success.
The WebP target sets
`-max_len=262144` to cover its full compressed-byte limit. Its libwebp 1.5.0 seeds
encode 1×1 RGB `[10,20,30]` at quality 80 and lossless RGBA `[10,20,30,127]`; the
animation wraps two lossy frames at 100 ms each, and the corrupt seed retains only
the lossless dimension header. The chat-body target starts after MLS authentication,
uses production plaintext unpadding and body decoding, and redecodes every accepted
body after encoding it. Its valid padded-text seed gets mutations past the length
prefix, and `-max_len=102400` covers the 100-KiB signed mailbox envelope bound.
The keypackage target's deterministic publish/replica seeds reach `KeyPackageRecord` decoding with
a time-independent expiry, while the fetch seed reaches lookup validation. `-max_len=20480` covers
both sides of the 16-KiB signed-record acceptance bound without fuzzing at the much larger
transport limit. The client-reply, deny-reply and media-reply targets use `-max_len=1089536`, the
shared control-message bound. Their seeds reach nested envelopes and profiles, a signed deny list,
inventory manifests, signed media ownership and catch-up progress. Media shape checks cover every
manifest, but only the first hashes the response data to avoid quadratic fuzz-only work.
Node `puts.rs` and `delivery.rs` decode local or outbound records; their remote request boundaries
are covered by the mailbox, keypackage and replication targets rather than duplicated as replies.
Seed replay does not establish fuzz coverage.
libFuzzer first runs every
input in `tests/fuzz/corpus/<target>/`, then mutates them; new inputs go to `build/fuzz-corpus/` and a
crash to `build/fuzz-artifacts/<target>/`, with the panic in the log. Local Docker runs retain
those directories under `build/docker-check-reports/<run>/`. Every target also writes
`build/fuzz-output/<target>.log`; a nonzero exit or a missing final `Done N runs in …` marker fails
closed, so a silent or truncated run cannot pass. `tests/test_fuzz_runner.py` rejects synthetic
panic, out-of-memory and incomplete-output fixtures and pins the existing 4096-MiB RSS cap.

**Corpus.** `tests/fuzz/corpus/` holds the inputs, minimized with libFuzzer's `-merge=1`; it is marked
binary in `.gitattributes`, so it has no diffs and no line count. To take in the inputs of a
nightly run (artifact `fuzz-<target>`), merge them into the target's directory with
`cargo fuzz run --fuzz-dir . -s none <target> corpus/<target> <new inputs> -- -merge=1`
from `tests/fuzz/` and commit.

**Crashes.** A crash fails the step; the CI failure becomes a bead through the
[CI report import](../agents/beads.md#ci-failures). Fix it, then copy the crash input
(`crash-<sha1>`) into `tests/fuzz/corpus/<target>/`: from then on every run replays it first, which makes
it the regression test.

## Coverage Policy

Update transport boundary tests exercise the actual `Client::fetch` using ureq
middleware that returns controlled HTTP responses and never continues the
network chain. They inspect the fixed GET/conditional header, response metadata,
status and cache admission; a separate test inspects the production HTTPS,
proxy, redirect, request-budget and identifying-header configuration. These
tests perform no DNS or external requests and do not replace live TLS/feed
acceptance before activation. ETag cases include a missing opening quote with a
valid closing quote, plus exact-bound and one-byte-over strong/weak tags; broad
malformed-header examples alone do not distinguish these operator regressions.

Bootstrap model-based proptests compare mailbox, profile, keypackage, deny-list and search
transitions with small reference models. Mailbox sequences include explicit-time expiry, reopen
and injected rollback, and recompute tokenless byte counters after every step; profile and
keypackage sequences include reopen. A separate media model exercises conditional ancestry
staging, retries, activation, reopen and rollback, reconciling pending, history and live bytes
after every step. Proptest failure seeds persist under `build/`. Search restart remains in its
deterministic generation suite.

A three-holder service test delivers signed replicas selectively to model a partition, then heals
with a late empty joiner and duplicate out-of-order revival/tombstone writes. Two fixed delivery
rounds bound convergence; no sleeps or wall-clock readiness guesses are used. This exercises
storage admission rather than the background network scheduler, which remains covered by the
protocol and Docker network suites.

Bootstrap storage fault tests use persisted SQLite triggers to fail profile replication, each
mailbox acknowledgement delete, media keep projection, and search-generation replay and
activation. They assert rollback of records, references and bytes, including after reopen.
`PRAGMA max_page_count` and `PRAGMA query_only` cover full and read-only stores. A child-process
test aborts after the second acknowledgement delete reports its injected SQL error; this checks
recovery of the store, but is not a simulation of power loss during a SQLite commit. WAL commit
durability follows the production `synchronous=NORMAL` contract in
[the bootstrap architecture](../architecture/bootstrap.md).

The search protocol suite includes deterministic worker saturation: it holds a
single-thread blocking pool, queues two admitted reads, and requires the next
read to receive `RATE_LIMITED` with a one-second retry while node info stays
responsive. Releasing the pool must complete the admitted reads. This complements
the ordinary concurrent-query test and keeps overload-path coverage independent
of how quickly an empty SQLite query finishes.

This is the single source of truth for coverage numbers; other docs link here.

| Item | Value |
|------|-------|
| Tool | cargo-llvm-cov 0.9.1 (pinned in `tools/docker/Dockerfile.dev` and `ci-base.yml`). `tests/scripts/rust-check.sh` steps `cov-build`, `cov-test` and `cov-report` make one instrumented build (`cargo llvm-cov show-env`), run the [tests](#flaky-tests) on it, then `cargo llvm-cov report`. Step `coverage` runs all three. |
| Metric | **Lines** (`data[0].totals.lines` of the LLVM JSON export). Regions, functions and branches are reported but not gated. |
| Aggregation | One number for the **whole workspace**. There is **no per-crate threshold**. |
| Threshold | Ratchet (practice B1): the total must not drop below `[coverage] lines` in `tests/scripts/baselines.toml` (88.4%, measured at 88.44% on 2026-10-23). When the total exceeds it by 0.5 points or more, the check prints the value to raise it to; raise it in the same change. Lowering it weakens the gate; it was lowered once, from 87.8%, when bootstrap's inline test modules moved to separate `tests.rs` and `tests/` files, which cargo-llvm-cov leaves out of the report, so their covered lines left the total. |
| Changed lines | At least **80%** (`MIN_DIFF`) of the instrumented Rust lines changed since `COVERAGE_BASE` must be covered: the working tree is diffed (`git diff -U0`) against it and matched with `coverage.lcov`. CI sets the PR base or the pushed-over commit; locally, for a new branch and after a forced push (the pushed-over commit is gone) it is `origin/main`. On failure the first 50 uncovered `path:line` are printed. |
| Scope check | Fails with "Partial workspace coverage" unless files from all 8 crates appear: bootstrap, client, ffi, identity, messaging, p2p-net, profile, video |
| What the figure covers | Only the Rust workspace under `rust/`. The client code under `clients/` (desktop Rust in `clients/desktop` and the platform crates, Kotlin, Swift, desktop JS) is about as large and is **not measured**; the check prints a per-part summary that lists each of those parts as "not measured". The workspace figure is not project coverage. |
| Exclusions | `--ignore-filename-regex '/registry/\|/dyapp[.]uniffi[.]rs$'` — dependency sources and the generated UniFFI scaffolding. Hand-written `lib.rs` files are **not** excluded. |
| Outputs | `coverage.json`, `coverage.lcov`, `coverage.txt` |

### Where the gate runs

| Entry point | Gated? | Notes |
|-------------|-----------------|-------|
| GitHub Actions: `ci.yml` → `ci-base.yml`, step "coverage" | Yes | Runs `rust-check.sh cov-report` on the runner after `cov-build` and `cov-test`; reports uploaded as artifact `rust-workspace-coverage`. No codecov. |
| `make coverage` / `make coverage-check` | Yes | Same `docker-test.sh coverage` |
| `bash tests/scripts/docker-test.sh all`, `make test-all`, `make pre-push` | Yes | `all` includes coverage |
| `bash tests/scripts/check-quality.sh --coverage` | Yes | Delegates to `docker-test.sh coverage` |

Whether the CI check is **required for merge** depends on branch protection, which is not in the
repository and has not been verified.

### Coverage subprocesses

Rust integration tests that call `.env_clear()` on a child process must forward
`LLVM_PROFILE_FILE` from the test runner. Otherwise the instrumented child writes
`.profraw` files into its working directory and can break tests that assert that
directory stays empty. The fast pre-commit check catches this pattern in staged
Rust integration tests; CI still runs the instrumented test suite.

### Per-crate targets (not enforced)

These are aspirations for test planning. No script checks them.

| Crate | Target (lines) | Strategy |
|-------|----------------|----------|
| identity | 90% | Signing, verification, key handling |
| profile | 90% | Version ordering, tombstones, validation |
| p2p-net | 75% | Swarm setup, DHT routing |
| messaging | 90% | All message states, retry logic |
| video | 80% | Session machine, codec negotiation |
| bootstrap | 75% | Storage, replication, rate limit |
| ffi | 60% | Type conversions only (Rust layer tested) |

### UI / platform coverage

There is **no instrumented coverage** for Swift, Kotlin or web UI code: no `-enableCodeCoverage`,
JaCoCo/Kover or `test:coverage` script is wired into any gate. Any UI coverage percentage in
[ui-testing.md](ui-testing.md) is a target only.

### Saved report

In CI, reports go to `build/coverage[.<run id>]/`. A local Docker run retains them under
`build/docker-check-reports/<run>/coverage.<run id>/`. The command
`python3 tests/scripts/export-coverage.py DESTINATION` copies the latest complete local report.
When splitting inline Rust unit tests, keep their previously measured coverage:
`cargo-llvm-cov` excludes files named `tests.rs` or `*_tests.rs` by default.
Use ordinary module filenames for these moves; do not change the coverage filter
or lower the baseline to compensate for a source-file split.

The exporter prints `OK coverage-export` or mapped failure details; `--raw`
keeps direct Docker diagnostics. Exported coverage files retain their formats.

## Local Testing

### Before Committing

```bash
# Run all tests + lints
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --workspace -- -D warnings

# Check coverage locally (Docker; see Coverage policy)
make coverage
```

### Quick Test

```bash
# Fast subset
cargo test --lib messaging  # Just the messaging crate
cargo test --test integration_tests -- hybrid_clock
```

## Test Naming

All test functions follow pattern:

```text
test_<module>_<behavior>_<outcome>
```

Examples:

- `test_hybrid_clock_ordering`
- `test_video_session_state_transitions`
- `test_bootstrap_cleanup_removes_expired`
- `test_hybrid_clock_observe_moves_past_remote`

## Debugging Tests

```bash
# Show println! output
RUST_LOG=debug cargo test -- --nocapture

# Run single test
cargo test test_hybrid_clock_ordering -- --exact

# Run with backtrace
RUST_BACKTRACE=1 cargo test
```

## Performance Testing (Future)

Benchmarks using `criterion`:

```rust
#[bench]
fn bench_hybrid_clock_now(b: &mut Bencher) {
    let clock = HybridClock::new();
    b.iter(|| clock.now());
}
```

**Run:** `cargo bench`

## Platform-Specific Tests

Platform suites include native-core integration and UI scenarios. Commands and report export:
[UI testing](ui-testing.md).

Android `NativeStickerExchangeTests` drives two isolated native identities through the suite-owned
node without an Activity: sticker import/send, explicit pack save, authenticated frame/collection,
bounded picker page, resend, recent-choice readback and core notice output that must not reveal
older retained unread text. Completed mailbox passes drive readiness with a fresh deadline per
transition; hidden controls must not add history rows. Peer setup likewise waits for the profile
proof's solved result and node activation, each with its own failure deadline; node checks consume
the remaining budget rather than a fixed retry count and retain final rows in failure diagnostics. The test APK carries a deterministic USTAR fixture containing
one manifest and the repository's lossless-alpha WebP seed. Compilation is not execution evidence;
the existing native Android suite must run this scenario before release acceptance.

Android `NativeAppLockStoreTests` uses isolated cache files and actual common native callbacks:
legacy wrapped PIN records, failure counts across reopened facades, failed marker-sync refusal and
corrupt-record fail-closed behavior. Pure JVM `AppLockStoreTests` now covers opaque protected
file IO only; the shared core owns and tests authentication/counter policy. Existing
`AppLockUITests` and `LockSetupTests` retain UI/OS-prompt acceptance. These Android instrumentation
scenarios still need execution evidence; SDK compilation is insufficient.

iOS `AppLockStoreTests` calls the real common native policy over an isolated in-memory protected
IO adapter, including literal legacy Keychain framing, five attempts across reopened handles,
failed counter-reset persistence, corrupt records and initial-only replacement refusal. It does
not substitute a fake PIN verifier. Its existing `AppLockUITests` remains the OS/UI acceptance;
both suites run in native iOS CI, without a local simulator.

iOS `AppLockTimerTests` drives the real common timer through `AppLockSession` with explicit
monotonic event times: quick background return, exact expiry, late input, backwards clocks,
observed-mode re-enablement and refused background/disabled unlock. These tests contain no
sleep. The production UI wakeup uses the core's remaining duration and is replaced by actual
interaction/lifecycle events.

The Android release dependency image uses the Google Cloud Maven Central mirror during cache
priming and subsequent Gradle runs so the repository identity stays consistent.
The Android build container retries Gradle up to twice for Maven Central HTTP 429, preferring
its Google Cloud mirror on retry. The dependency cache, pins and verification still apply.
The Android build artifact keeps every attempt under `build-provenance/`. The console reports the
retry and prints the final attempt output. Other failures exit immediately. The shell fixture
runs the same retry function with a Maven Central HTTP 429 followed by terminal lint failure and
checks the mirror, retained logs and final status.

| Platform | Command | Runs where |
|----------|---------|------------|
| Android unit (1 JUnit) | `make ui-test-android` | Docker, local + CI |
| Android instrumented (API 31 emulator, no KVM) | `make ui-test-android-emulator` | Docker, local + CI |
| Linux (6 cargo tests + 7 Xvfb smoke cases) | `make ui-test-linux` | Docker, local + CI |
| All three Docker suites | `make ui-test` | Docker |
| iOS / macOS (1 XCTest + 5 XCUITest each) | none locally (`apple-test-in-ci.sh` exits 2 outside Actions) | CI, macos-15 |
| Windows (4 cargo tests + 13 smoke cases) | `cargo test --manifest-path clients/windows/Cargo.toml --locked`; `cargo test --locked -p dyapp-bootstrap storage::tests::free_space` | CI, windows-2022 |

Native Rust wrapper tests run in the Cargo workspace suite; they do not replace platform execution.

## Manual release QA

Use the artifacts named by the release owner. Record the source commit, tag or rehearsal run,
artifact names and digests, operating system version, and each result in the platform's QA task.
Use the linked manual to verify checksums and provenance before installing. For each failed
step, link a defect. Record account or device steps that still need an operator. A smoke run
on a rehearsal records evidence for that rehearsal's files. The release rehearsal verifies the
provenance and checksums of `linux-client-release`, then uses those exact packages for the Linux
row. The `linux-release-qa` receipt records the source, run and attempt, package SHA-256 digests,
and the passing install or extraction, setup visibility, and clean exit on each system.
The macOS rehearsal checks the extracted universal ZIP. Its accessibility probe waits for
`Create ID`, requests normal app termination, and requires a zero exit status. The
`macos-release-qa.json` receipt in `release-evidence-macos` records the source, ZIP digest,
runner version, both architectures, and the launch result. A runner that cannot inspect
accessibility, or an app that exits before showing setup, fails the rehearsal.
The Android install probe checks the emulator API from inside its container before installing the
signed APK. The rehearsal records API 31 after the exact APK reaches first-run lock setup through
UniFFI. The install step retains the API and startup markers in its job log.
The daemon rehearsal verifies provenance and checksums for the DEB, tarball, and Docker image
archive in `dyappd-release`. It installs the packages in clean Debian 12 containers and starts
the loaded image with a fresh volume and no external network. Each check requires a running
status, exit code zero after SIGTERM, and a stopped status. The `dyappd-release-qa` receipt
records the source, run and attempt, artifact SHA-256 values, and the tested Docker image ID.
The released GHCR image is checked separately by manifest digest after publication.

| Platform | Checks on the release artifacts |
|---|---|
| [Linux](../manuals/linux.md) | Install the amd64 DEB on clean Debian 12. Extract and launch the tarball on Debian 12 and Ubuntu 24.04 with the documented runtime libraries. On each installation, confirm setup is visible and the app exits cleanly. |
| [Windows](../manuals/windows.md) | Verify and extract the portable ZIP on a supported Windows host. Check the documented WebView2 requirement, open the executable, confirm setup is visible, and exit cleanly. Record any operating-system prompt observed. |
| [macOS](../manuals/macos.md) | Verify the universal ZIP, confirm the bundle contains both advertised architectures, and follow the documented launch steps on a supported Mac. Confirm setup is visible and the app exits cleanly. Record signing or notarization steps that require an Apple account. |
| [Android](../manuals/android.md) | Verify the signed APK and signing certificate, install it on a clean supported Android device or emulator, confirm the installed version and launcher icon, and open the app to setup. Record the OS installation prompt if present. |
| [iOS](../manuals/ios.md) | Verify the unsigned IPA and inspect the app bundle, device architecture and version. If an account holder is available, follow the manual to sign and install on a supported device, then open the app to setup. Record the separate signed-device result. |
| [Bootstrap node](../manuals/bootstrap.md) | Install the DEB and run the tarball on the hosts covered by the manual. Pull the published GHCR image by its verified digest and start it with a fresh data directory. For each channel, confirm startup, a successful status check and clean shutdown. |

### Why

The rehearsal uses the bytes from the release build so acceptance covers its packaging and
entrypoint. A candidate Docker archive identifies the image by config ID. The published GHCR
manifest digest identifies the image distributed through the registry.

## Deployment Checklist

Before shipping:

- [ ] All CI checks pass (test suite, fmt, clippy, coverage, audit)
- [ ] Integration tests pass locally
- [ ] Workspace line coverage at or above the baseline, changed lines ≥80% (`make coverage`)
- [ ] No clippy warnings
- [ ] Security audit clean
- [ ] Platform builds compile
- [ ] CHANGELOG.md updated
- [ ] Version bumped (Cargo.toml)

## Known Limitations

1. **No end-to-end multiparty tests** (3+ peers) — would require actual network
2. **No real WebRTC connection tests** — an offer is answered by a second peer connection in one process, but no test reaches `connected` or exchanges media (see [Video](../architecture/video.md#testing))
3. **No real codec tests** — codec info tested, actual transcoding skipped
4. **No performance benchmarks** — not required for Phase 1-9, added in Phase 10+

## Future Enhancements

- [ ] Load testing (k6 scripts for bootstrap server)
- [ ] Multi-peer sync simulation (signed profiles, HLC-ordered messages)
- [ ] Hardware acceleration tests (iOS metal, Android Vulkan)
- [ ] Battery/power consumption profiling
