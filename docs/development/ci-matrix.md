# CI Matrix and Workflow Inventory

> Workflow inventory follows `.github/workflows/*.yml`; configured checks are not runtime proof.
> Inspect source-bound job results and artifact receipts for acceptance.
> Branch protection lives in GitHub settings, not in the repository, so **which checks are
> required for merge is unknown** (see [Required checks](#required-checks)).

## Entry point

`ci.yml` (name **ci**) runs on pushes to `main`, every tag push, every `pull_request` and
`workflow_dispatch`. An open PR uses its PR run rather than a duplicate branch-push matrix.
Other branch heads need a PR or manual dispatch. Pull requests select jobs from the
[candidate-tree diff](ci-base.md#pull-request-job-selection). Desktop smoke changes with Markdown
select Core and native Linux, macOS and Windows. Known prototype, tooling and test inputs can
select individual Core jobs. Main, tag and manual CI runs select the full matrix.
Check names remain `ci / <job>`, e.g. `ci / native - ios`, `ci / core / quality`.
The iOS build job compiles the device app and packages signed simulator tests and the
loopback node once. Eight simulator jobs run the main, launch, unit, chats, settings, profile,
conversations and search selections with `test-without-building`. The Chats job exports profile
sharing, stickers and incoming profile views to `ios-screen-evidence-chats`. If XCTest fails, the
job attempts each capture group independently and retains any exports for diagnosis. Full evidence
still requires the provenance manifest from a successful job. The main job runs the two isolated
scenarios and exports identity persistence evidence. The Profile job exports EN/RU Profile and
search recovery evidence in `ios-screen-evidence-profile`. Its XCTest recovery runs only the
launch-failed and unstarted Profile scenarios, once within the existing 60-minute job deadline.
`apple-ios-profile` retains both attempts and the per-scenario bundle inventory after recovery.

A newer run of the same event and ref cancels the older one, so `ci` and `codeql` spend no runners
on a commit that has been superseded. A commit that was pushed over therefore shows `cancelled`
and has no result of its own: to wait for evidence from a run, hold the next push. The cache-saving
steps skip on cancel, so a long burst of pushes reuses the older cache until one run finishes.

```text
ci.yml ("ci")
  ├─ core     ──▶ ci-base.yml ──▶ quality, build, mutants, fuzz, required
  ├─ docker   (Android build and unit)
  ├─ docker-emulators (primary, permissions, lifecycle; needs docker)
  ├─ linux
  ├─ apple    (matrix: ios, macos)
  ├─ windows
  └─ summary  needs [core, docker, docker-emulators, linux, apple, windows], if: always()
```

`ci-base.yml` is `workflow_call` only. Rust-core jobs are documented in [ci-base.md](ci-base.md).

## ci.yml jobs

**docker - android** also runs in Docker; `core` and **native - linux** run directly on the
runner (see [ci-base.md](ci-base.md#jobs)). The Docker job first deletes the
runner's preinstalled .NET, Android SDK, GHC and tool cache (step `free disk`): with the buildx
layer cache, each image exists twice, in the buildx builder and, after `--load`, in Docker. Only
`main` writes the caches; other branches and pull requests read them (`docker-local.py` drops
`--cache-to` unless `GITHUB_REF` is `refs/heads/main`, and the `actions/cache` save and
`rust-cache` steps have `save-if` set to `main`), because branch-scoped copies pushed the GHA
cache past its 10 GB limit. Native Linux and Apple jobs additionally set Rust
cache `lookup-only` on tag refs: tagged artifacts never restore mutable CI build
state, and the main-only save guard also prevents tag writes. Regular main and
pull-request runs retain their existing restore behavior.

| Job (check name) | Runner | What actually runs | Artifact | Status |
|------------------|--------|--------------------|----------|--------|
| `core` | — | Calls [ci-base.yml](ci-base.md) | `rust-workspace-coverage` | Working pipeline |
| `linux` → **native - linux** | ubuntu-24.04 | `ci-setup.sh linux` (apt packages mirroring `tests/docker/Dockerfile.linux-test`, toolchain 1.99.0), rust-cache, `linux-test.sh`: builds `clients/linux/` with `--features ui-smoke` and writes `build/unit-build.json`, runs the unit binaries, then `desktop-smoke.py` on the Tauri app under Xvfb | none (logs only) | Shell app |
| `docker` → **docker - android** | ubuntu-24.04 | Build `dyapp:android-tools` with the BuildKit GHA cache; restore Gradle/cargo dependency downloads and save them immediately after a successful build/unit step; compile the x86_64 FFI and bindings, build/lint APKs and run JUnit checks. Publish the base/upgrade/test APKs, `dyappd` and the host PNG client example for the emulator jobs. | `android-runtime-packages`, `android-build-check-output` | Shell app |
| `docker-emulators` → **docker - android-emulator** / **docker - android-permissions** (API 31 / API 37) | ubuntu-24.04 | After `docker`, run API 31 and API 37 lanes in parallel on separate runners with `fail-fast: false`. Download the same runtime packages and build only the required cached toolchain image. API 31 keeps the full instrumentation, real host-to-Android PNG phase, worker lifecycle and legacy LAN coverage; API 37 keeps isolated grant/deny/regrant/revoke coverage against LAN and non-LAN destinations of the same node, with restored-profile and route/identity receipts, then actual foreground denial/retry/grant dialogs through MainActivity. The foreground run restores permission even on failure and retains its own JUnit report. Its second bridge uses the reserved TEST-NET range without Internet access or added privileges. A separate 15-minute startup step awaits Compose emulator health before the 37/30/15-minute test budgets begin for primary, lifecycle and permissions. The primary suite also installs separately signed Release app/Macrobenchmark packages and writes the D6 candidate cold-start report after its ordinary tests. The job backstop is 55 minutes for primary and 45 for the other lanes. Instrumentation failure deadlines reset on completed tests and dedicated phase callbacks. | `android-check-output`, `android-permission-check-output` | Shell app |
| `ios-build`, `apple` → **native - ios build**, **native - ios** and its eight suffixed test jobs | macos-15 | Build ARM64 simulator products once, using Cargo and Xcode build caches on branches. Up to two test jobs run at a time. Each downloads the same products and runs its XCTest selection on an independent simulator. The Settings job records the EN/RU Photos journeys and download-policy persistence. The Startup job downloads separate Release products and writes the D6 candidate cold-start report. | `ios-test-products`, `ios-startup-products`, `apple-ios-build`, `apple-ios*`, `ios-screen-evidence-settings` | iOS client |
| `apple-macos` → **native - macos** | macos-15 | Cargo unit tests with login Keychain enabled, `build-macos-client.py --profile debug --features ui-smoke`, then shared `desktop-smoke.py` on the bundled executable with pinned axe-core. A separate Release UI-smoke bundle produces the D6 candidate cold-start report. | `apple-macos` | macOS client |
| `windows` → **native - windows** | windows-2022 | Rust 1.99.0; `cargo build` + `cargo test` with `--features ui-smoke` of `clients/windows/Cargo.toml`; full `desktop-smoke.py` on the test-enabled exe | `windows-app-and-ui` (exe + `desktop-ui-results.json`) | Shell app |
| `summary` → **required** | ubuntu-24.04 | Requires every job to succeed | — | Working |

If macOS executable architecture validation fails after Cargo builds, the `apple-macos`
artifact retains `executable-architecture.json`. It includes the path, expected and detected
architectures, `lipo` exit status and diagnostics, and the file's size, mode, signature bytes
and SHA-256 when readable. Use this evidence to distinguish a missing or invalid executable
from an architecture mismatch.

The Android, Linux, Windows, iOS and macOS UI suites exercise Russian strings as well as their
existing English or pseudo-locale cases. The `quality` job checks Russian catalogue parity with
English, so adding a visible UI key without its translation fails before release.

### Acceptance limits

The Android build job packages the shared Rust JNI library and generated bindings in base,
upgrade and test APKs. The emulator jobs install those exact packages and execute their
instrumentation and lifecycle phases; inspect named first-pass results before closing a task.
Desktop jobs compile and exercise their actual native clients. A green job establishes its
recorded checks, not complete Linux feature parity or the separate visual review.

The push matrix does not prove production signing or final release-byte hardening.
Unsigned release-size/reproducibility producers and protected signing workflows retain those
separate obligations; a debug APK or native smoke result cannot satisfy them. See
[build.md](build.md) and [ffi-bindings.md](ffi-bindings.md).

## Other workflows

Kotlin CodeQL resolves dependencies before compiler tracing. That preflight keeps Gradle `--info`
and `--stacktrace` in its captured raw log so cold repository, metadata and plugin-resolution
failures retain their causes. If Maven Central throttles a request or reports a missing resource
and resolution fails, the preflight retries once through the same Google Cloud mirror as Android
CI. The successful repository setting carries into traced compilation.
Both failure logs are available as workflow artifacts.
The pinned Java setup caches Gradle dependencies across jobs using build-script, wrapper and
verification-metadata inputs. Traced compilation disables build-cache reuse and reruns tasks; cache
restoration cannot replace real compiler extraction or bypass strict dependency verification.
Run `gh workflow run codeql.yml --ref main -f cold_kotlin_cache=true` to prove Kotlin resolution
from an empty Gradle user home. The dispatch skips other languages and leaves the Rust and JNA
caches available. The Kotlin output artifact records creation of the empty home before resolution.
Every CodeQL initializer uses `.github/codeql/codeql.yml` to exclude the disposable root `build/`
directory, including generated UniFFI Kotlin bindings. Working source and seeded fixtures under
`clients/` remain in the traced analysis.

These workflows run separately from `ci.yml`. The manual `android-visual.yml` workflow accepts
dispatches from `main` and uses that dispatch commit for its tooling and emulator image. The
tooling build imports the shared BuildKit cache and disables export. The visual runner downloads
the exact runtime artifact selected by the producer validator, verifies the archive digest and
stages only two APKs before Compose starts. Capture containers mount the trusted test scripts
read-only and leave the ZIP on the host. See the
[capture provenance contract](../testing/ui-testing.md#what-is-tested) for source and artifact receipts.

| Workflow | Triggers | Jobs | Notes |
|----------|----------|------|-------|
| `batch-policy.yml` (batch-policy) | push to `main`; every PR targeting `main` | **commit-batches** | Checks every proposed non-merge commit with the base branch's checker and policy; the `main` ruleset requires this status. [Small batches](code-quality.md#small-batches). |
| `codeql.yml` (codeql) | push to any branch, every PR; weekly Sat 00:00 UTC; manual `workflow_dispatch` | **codeql - rust / python / actions / javascript-typescript** (no build); **codeql - kotlin / swift** (security-and-quality after Gradle/Xcode builds); **analyze - rust** (clippy, cargo deny) | Kotlin compiles `clients/android` on Ubuntu against UniFFI bindings from a host core build (Rust 1.99.0), skipping the NDK core; Swift builds the iOS core and app on macOS. The Clippy job uses pinned Rust 1.99.0 and the enforced repository policy, then uploads `clippy.sarif` to code scanning. The converter collapses identical library/test-target diagnostics, preserves distinct messages, locations and severity, and emits no partial SARIF after a failed or incomplete collection. Complexity findings (`too_many_lines`, `cognitive_complexity`, `excessive_nesting`) of functions still within their row in `tests/scripts/rust-complexity/workspace.json` are left out, so code scanning shows only regressions and unmatched findings; if the function parser fails, every finding stays. Its `cargo deny` reports remain advisory; cargo-deny 0.20.2 comes from `taiki-e/install-action`. |
| `security.yml` (security) | push to any branch, every PR; weekly Sun 00:00 UTC | **audit** (`cargo audit --file` for every tracked `Cargo.lock`, prebuilt cargo-audit 0.22.2 from `taiki-e/install-action`; fails on vulnerabilities, prints unsound/unmaintained warnings); **sbom** (prebuilt cargo-sbom 0.10.0 release binary, checked by sha256; SPDX 2.3 JSON, artifact `sbom`); **review-dates**, scheduled runs only (`check-advisory-ignores.py --expiry`: fails on an advisory review date that has passed or is less than 14 days away) | Online, toolchain from `rust-toolchain.toml`; separate from the `cargo deny` step in ci-base. |
| `reproducible.yml` (reproducible) | daily 03:17 UTC; manual `workflow_dispatch` | **release - dyappd / linux / android / ios / macos / windows**, two fresh release builds per target (Android compares unsigned APK/AAB and native libraries), SHA-256 comparison | Pinned Rust 1.99.0 on ubuntu-24.04; reports and build logs archived. Measured Ubuntu executable size budgets also enforced. Independent from push/PR checks; [scope and diagnosis](ci-base.md#reproducible-builds). |
| `release-sizes.yml` (release-sizes) | daily 04:17 UTC; manual `workflow_dispatch` | **release - windows / android / ios / macos**, unsigned Release EXE/APK/AAB/IPA/macOS ZIP measurements | Measured Windows Release EXE size budget enforced, with exact current-commit comparison range; unsigned APK/AAB (offline in `dyapp:android-test`), device IPA and universal macOS ZIP budgets are also measured and enforced. Windows ZIPs omit `ui-smoke` and are checked for absent hooks, rendered setup and clean close through Windows UI Automation; the push/debug job retains the full injected suite. [Size policy](ci-base.md#artifact-size-budgets). |
| `mutants.yml` (mutants) | weekly Sunday 05:23 UTC; manual `workflow_dispatch` | **mutants - plan**, **69 shard jobs**, **mutants - score** | Full cargo-mutants run over 64 round-robin partitions. Shards 31, 54, 55, 57 and 58 each run as two jobs, with at most four jobs running simultaneously. Shard jobs use build-only Rust setup. The score job reads `mutants.out/outcomes.json` inside each downloaded shard artifact. `check-mutants.py` holds the score at `[mutants] score` in `baselines.toml` and fails on any missed mutant in `[mutants.invariants]`. [Mutation testing](../testing/README.md#mutation-testing). |
| `fuzz.yml` (fuzz) | daily 01:41 UTC; manual `workflow_dispatch` | **fuzz - one job for every target declared in `tests/fuzz/Cargo.toml`** (17 currently) | One hour of cargo-fuzz per target; a test keeps the matrix equal to the declared target inventory; artifacts `fuzz-<target>` keep new inputs and crashes. [Fuzzing](../testing/README.md#fuzzing). |
| `rehearsal.yml` (rehearsal) | manual `workflow_dispatch` with input `from` (git ref) | **rehearsal** | First-deployment rehearsal with production defaults, upgrading from `from`; about 3 h, artifact `rehearsal-check-output`. [First deployment](../manuals/bootstrap.md#first-deployment). |
| `linux-package-acceptance.yml` | packaging and bootstrap PRs, Tuesday 03:17 UTC, manual `workflow_dispatch` | **linux package acceptance** | Debian install and upgrade, Debian and Ubuntu tarballs, and bootstrap image startup before tagging. BuildKit caches the prepared dev image layers. If a pinned tool download fails, the build log identifies the tool and URL. |
| `scorecard.yml` (scorecard) | weekly Monday 04:37 UTC; push to `main`; manual `workflow_dispatch` | **scorecard - publish**, **scorecard - score** | OpenSSF Scorecard to code scanning and the Scorecard API; `check-scorecard.py` reports the score against the advisory `[scorecard] score` reference. [Scorecard](../security/assurance.md#openssf-scorecard). |
| `python-lint.yml` (python) | path-filtered pushes touching Python sources/stubs, configs, locks or checker/workflow paths; every PR | **flake8** (shared Python stage) | Ruff format, flake8 7.4.1, strict mypy 2.4.0 and exact `noqa` validation. Formatter and type-check libraries use shared SHA-256 installers; flake8 dependencies use `.github/requirements-lint.txt` with `pip --require-hashes`. |
| `ios-analyze.yml` | Ready PR events and main pushes affecting iOS app Swift sources, the XcodeGen project, or the analyzer runner | **native - ios analyzer** | Cold simulator compile, complete compiler input inventory and SwiftLint unused-code rules. A known unused import and declaration must fail in the same runner before the app result can pass. Ordinary iOS builds preserve their caches. [Swift linting](linting.md#swift-swiftlintyml). |
| `nightly-health.yml` (nightly-health) | `workflow_run` completed for codeql, fuzz, mutants, release-sizes, reproducible, scorecard and security, acting only on scheduled runs; manual `workflow_dispatch` with input `run_id` | **nightly-health** | `tools/scripts/nightly-health.py`: a failed scheduled run opens the issue `nightly: <workflow> failing` (label `nightly-failure`) with a reproduction checklist, or comments on the open one with the failed jobs and steps and the count of failures in a row; a green scheduled run closes it. The only workflow with `issues: write`. |

Security and release retry transient downloads of the pinned `cargo-sbom` binary. Both workflows
verify SHA-256 before executing the generator.

A manual `codeql` dispatch with `seeded=true` creates uncommitted known-vulnerable Kotlin and Swift
sources, builds them and requires `java/sensitive-log` and `swift/cleartext-logging` SARIF results
at those paths. Seeded mobile runs keep SARIF on their runners. The Kotlin check prints counts for
the fixture path, expected rule and their intersection. Ordinary mobile runs upload their SARIF
to Code Scanning.

## Required checks

The `required` job validates the primary CI plan and the results of its selected job groups.
The reusable Core workflow checks its own child results. PR guard and commit-batch policy, CodeQL,
Python lint, security, and Linux package acceptance report separately. Manual prototype captures
and release workflows supply their own source-bound receipts. Check effective required statuses
and branch rules in GitHub before delivery.

## MSRV

There is no separate MSRV job. All Rust builds in ci-base use the pinned toolchain
(`1.99.0`, set through `RUSTUP_TOOLCHAIN`), which equals `rust-version = "1.99"`, so the declared MSRV is
exactly the toolchain CI builds with. Nothing tests an older compiler, and `codeql.yml` and
`security.yml` use floating `stable`. Locally, `make msrv` runs `cargo check` in
the same pinned container. See [git-conventions.md](git-conventions.md#rust-version-msrv).

## Reproducing locally

| CI job | Local command |
|--------|---------------|
| ci-base `core` + `quality` | `bash tests/scripts/docker-test.sh prepare` then `bash tests/scripts/docker-test.sh all` (also runs UI suites); same `rust-check.sh` steps, offline in the dev container |
| native - linux, docker - android | `bash tests/scripts/ui-test.sh prepare`; `bash tests/scripts/ui-test.sh linux` (runs `linux-test.sh` in the linux-test image) / `android` / `android-emulator` |
| native - ios / macos | Not reproducible locally: `apple-test-in-ci.sh` exits 2 unless `GITHUB_ACTIONS=true` |
| native - windows | `cargo test --manifest-path clients/windows/Cargo.toml --locked` on Windows |

## Related

- [ci-base.md](ci-base.md): the Rust core pipeline.
- [Coverage policy](../testing/README.md#coverage-policy).
- [Docker testing](../testing/docker.md).
