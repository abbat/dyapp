# Check output inventory

Finite project checks use the [shared contract](code-quality.md#check-output):
one `OK <id>` on success; `FAIL`, an owning `FIX` anchor and selected `DETAILS`
on failure, with the original exit status and a full raw-log path. Unknown
diagnostics still fail and retain their raw evidence. Nested mapped failures
produce one frame. Signals and mandatory cleanup failures remain failures.
Explicit raw-log copies are unbuffered: each captured chunk is available before
normal shutdown, including small diagnostics from an interrupted process.
The iOS release packager reports a failed Mach-O check under `FAIL apple-package`.
Its package output is retained in `package.log` in the Apple release evidence.
The expected flags are documented in the [iOS manual](../manuals/ios.md).

Standalone hardening failure logs are owner-only. Native Actions steps and local Docker
package checks write under the collector's UID. Android tagged, size and reproducibility
builds reserve container stdout for raw hardening diagnostics and keep ordinary build output
on stderr. The host captures the diagnostic stream in a mode-0600 file outside the container
report mount and includes it in the job's evidence. The tagged build uploads it on failure.
BuildKit checks run in an image layer and report their failure details through the captured
build output.
Docker capture recognizes BuildKit terminal `ERROR:` lines, including numbered build-step
prefixes, so artifact-export failures retain their cause without replaying compiler progress.
The Android release failure artifact also includes `build/check-output/` and
`build/docker-check-reports/`: image construction can fail before the container creates its
hardening log, and that earlier phase must retain the actual compiler or packaging error.

The authoritative ID, parser and documentation-anchor map is
`tools/scripts/check-output.json`; repository validation checks it. The tables below
identify entry points and data consumers without maintaining a second map.

## Why Android hardening uses a separate stream

The Android image prepares writable build caches for UID 1000. The host runner can have a
different UID, so it opens the diagnostic file itself and owns its private mode. The container
spools the hardening check's raw output separately so the normal build wrapper can capture
the public failure summary.

## Make and shell entry points

Make suppresses recipe echo; `make -n` shows the command plan. Composite targets
may run several finite stages, each with a result.

| Entry points | Quiet owner |
|---|---|
| `test`, `build`, `release`, `test-all`, `coverage`, `coverage-check`, `security`, `audit`, `deny` | `docker-test.sh`, Docker capture, mapped Rust stages |
| `test-integration` | mapped Cargo integration, network and memory stages |
| `quality`, `lint`, `check`, `pre-commit` | `check-quality.sh`; tool-level mapped checks |
| `fmt`, `msrv`, `doc` | explicit mapped Cargo commands inside Docker capture |
| `lint-web`, `quick-check`, `lint-python`, `lint-proto`, `lint-swift`, `lint-android`, `lint-linux`, `lint-rust-api` | mapped language/API checks and Docker capture; quick-check also runs formatting and SwiftLint |
| `deb`, `image` | Docker build/package stages; `image-test.sh` |
| `ui-test`, `ui-test-android`, `ui-test-android-emulator`, `ui-test-linux`, `ui-prototype`, `ui-prototype-android` | `ui-test.sh`; Docker/native test frontends |
| `mutants`, `fuzz`, `rehearsal` | mapped Rust stages inside Docker capture |
| `fmt-write`, `fmt-web`, `fmt-python`, `fmt-proto`, `fmt-kotlin`, `fmt-swift` | explicit formatting writers inside Docker capture |
| `pre-push` | `test-all` |
| `prepare`, `install` | Docker build capture; explicit preparation, subject to install permission |
| `help`, `ui-test-shell` | help or interactive mode, not a finite quiet check |

`docker-local.py` owns Docker build/run/configuration failures and stop cleanup.
`rust-check.sh` owns Rust build/test/coverage/network/memory stages and delegates
quality/security to their mapped tools. `linux-test.sh`, `build-apple-core.sh`,
`apple-test-in-ci.sh`, `apple-test-in-ci.py` and `build-android-release.sh` use mapped frontends.
Apple CI restrictions and Android offline dependency requirements still apply.

`android-test-in-container.sh`, `rust-command-in-container.sh`, `build-deb.sh`,
`deb-test.sh`, `tarball-test.sh`, `prototype-run.sh` and `prototype-shots.py` are internal
stage bodies. Their raw compiler, package-manager
and test output is captured by the owning Docker stage. `client-deb-test.sh --session` also runs
its accessibility unit fixture inside that enclosing capture; the production UI driver has its
own mapped frontend. The production Windows composite action captures its PowerShell UI check
with the same production-smoke contract. The Android emulator
is a streaming service. None of these is a supported standalone host check;
in particular, package-test containers copy only their self-contained script.

## Standalone check frontends

Check scripts below are under `tests/scripts/`; shared runners and release scripts are under `tools/scripts/`. Default validation mode is concise;
explicit `--raw` retains direct output. Help is direct and read-only where offered.
Shell aggregate raw mode uses the first argument.

Native messaging smoke runs can retain `DYAPP_MAIL_STAGE` lines in Desktop process output,
Android Logcat and the Apple simulator's `chat-peer.log`. Use the fixed stage, nonnegative
elapsed milliseconds and bounded result code to locate the last observed transition. The
`mailbox_receive` stage covers both the mobile mailbox pass and the Desktop paged receive,
including errors before inbox work finishes. The sink is enabled only by native smoke fixtures
and receives no identity, address, message, profile or key data.

| Entry points | Role |
|---|---|
| `check-repository.py`, `check-batches.py`, `docs-sync.py`, `triggers.py` validation, `check-panics.py`, `check-clock.py`, `check-unused-public.py`, `check-dependency-age.py`, `check-advisory-ignores.py`, `check-security-evidence.py`, `check-sql-format.py` | repository and policy validation |
| `check-coverage.py` | coverage ratchet; metrics remain in report files |
| `check-junit-results.py`, `check-apple-results.py`, `check-instrumentation-results.py` | reject incomplete, empty or failing test inventories |
| `check-container-isolation.sh`, `check-auditable.py`, `check-hardening.py` | self-contained isolation/ELF/PE/Mach-O checks (hardening also accepts `--android-apk` for every packaged JNI library; Android failures link to the Android release profile); fixtures bind their fix pointers to the map |
| `network-test.py` | finite network/memory acceptance; raw mode retains node diagnostics |
| `run-cargo-unit-binaries.py`, `desktop-smoke.py`, `production-desktop-smoke.py` | real binary inventory and instrumented/production desktop execution |
| `check-no-ui-smoke.py` | reject empty/missing production artifacts and injected test hooks |
| `check-artifact-size.py`, `report-artifact-size.py`, `check-reproducible.py` | release validation/measurement; JSON files retain their schemas |
| `check-android-release.py`, `package-apple-release.py`, `apple-release-in-ci.py` | package/producer validation |
| `release-readme.py` | verify the source-bound visual producer and per-file attestations before staging the README release assets |
| `export-coverage.py`, `export-ui-results.py`, `export-ui-reports.py` | artifact copies; successful payloads are files, not stdout |
| `check-ci-results.py` | required-job results; missing, cancelled and skipped jobs fail |
| `search-model.py --self-check` | finite model assertions; default capacity report is separate data mode |

`run-check.py` is the shared runner. Every handled invocation also writes a sibling JSON report
with `schema_version: 1`, `check`, `exit_code` and non-negative `duration_ms`. The report contains
no command arguments and uses the raw log's UUID basename with a `.json` suffix, so existing raw
logs and artifact collection stay unchanged. A hard runner kill can leave only the raw log.
The repository's Desktop translation diagnostic also preserves the Node process status when the
checker fails without writing to stderr.
`check_dispatch.py`, `capture.py`, `memory_report.py` and `flow_metrics.py` are libraries, not
additional public check commands. Existing import users remain quiet.

## Data and operator exceptions

These are existing consumers, not exemptions for an otherwise quiet test.

| Output producer | Actual consumer |
|---|---|
| `triggers.py` diff arguments | quorum gate reads trigger JSON |
| `quorum-check.py` JSON/report | local exact-commit delivery gate and quorum evidence |
| `priority-proposal.py` JSON/report/check | local proposal fingerprint and human approval protocol |
| `flow-report.py` JSON/report | local weekly flow report and snapshot comparison |
| `release-checklist.py` JSON/Markdown report | protected release approval and complete attestation verification before publication |
| `ci-report-import.py` | local operator action updates beads; never invoked by CI |
| `search-model.py` default / `--bench` | human capacity tables in [search capacity](../architecture/search-capacity.md) |
| `search-bench.py` | measurement JSON read by that model; explicit benchmark progress is diagnostic |
| `clippy-to-sarif.py` | SARIF file from redirected stdout |
| Clippy `--message-format=json > clippy.json` | SARIF conversion; stdout must remain Cargo JSON |
| `cargo sbom > sbom.json` | SPDX artifact upload |
| CodeQL unsafe-location listing | advisory source-location inventory in the job log, not a pass/fail gate |
| Coverage raw report mode | JSON/LCOV/text metrics and the coverage validator |
| Help, `--raw`, `DYAPP_VERBOSE=1`, interactive shells | explicit command plan, direct diagnostics or interaction |

`ci-setup.sh`, checkout/cache/toolchain actions, XcodeGen setup and third-party
CodeQL actions are preparation or externally owned actions. They retain their
tool metadata; project check wrappers do not rewrite action protocols or install
tools. User permission for preparation remains a separate requirement.

## Local output and cleanup details

`make -n TARGET` shows the command plan. Use `DYAPP_VERBOSE=1` to stream a long check.
Interactive shells already stream, and quiet Compose checks disable the TTY. A failed stage
keeps its original failure if cleanup also fails. Failed mandatory cleanup fails a successful stage.

Local Rust checks run in a private host directory under `build/docker-checks/`. The launcher
removes its one-off container before reclaiming this directory. It retains check logs, coverage
and other diagnostic reports under `build/docker-check-reports/<run>/`. The Valkey socket and
cache live outside the run directory. The launcher leaves the run directory available for
diagnosis if container removal fails. The integration build uses `build/workspace/` to supply
binaries to the network containers. Release, package and Rust API documentation builds retain
their own outputs.

Use IDs registered in `tools/scripts/check-output.json`. Workflow display names do not register
new IDs. Prototype image builds use `docker` and rendering uses `ui-tests`; `tests/test_ci_output.py`
checks the actual runner dispatch with fixture tools.

`network-test.py --local BIN_DIR` uses mapped output by default. Raw mode retains bounded output
per node port across restarts and labels failures with the port. Combine `--raw` and
`DYAPP_VERBOSE=1` for live node output.

## Shell check failures

When a check discovers inputs, capture the discovery command's result in a separate
assignment. Propagate discovery failure and reject an empty selection before iterating.
A loop over command substitution can finish successfully without checking anything.

Bash suppresses `set -e` inside functions called from conditional tests, negations or
Boolean lists. Explicitly propagate failures from required commands in those functions.
Regression tests should exercise the failed command and empty selection paths.

## CI artifact diagnosis

Download the affected platform's artifact by name with `gh run download`. Android UI
reports under `platform-reports/android-*/` include instrumentation attempts, logcat,
a failure screenshot and loopback node logs. Apple bundles can exceed the capacity of
`/tmp`. Use `build/` for the download and `TMPDIR`.

Use `tools/scripts/artifact-member.py` for one file from a large artifact. Clippy
compiler spans and suggested fixes are in `clippy.json` in `analysis-check-output`.
For a terminal job, `gh api --allow-escape-sequences repos/{owner}/{repo}/actions/jobs/JOB/logs`
can retrieve the job log while other jobs are still running.

## CI ownership and evidence

`ci-base.yml` uses mapped Rust/quality/security stages. `ci.yml` uses mapped
Docker, Linux, Apple, Windows and required-summary checks. Native logs are
archived alongside their existing JSON/XML/screenshots. Desktop case reports can retain the final
recognized smoke transition in `last_transition` even if the native process times out. This field
contains only a fixed operation label and phase from a complete marker. The iOS failure summary
includes `loopback-transition.json`, with the last fixed-name loopback checkpoint for the current
case and for the latest failed case. Profile setup records `loopback-editor` around its wait for
the editable Bootstrap nodes row. `python-lint.yml` and the audit job in `security.yml` use mapped
checks and archive full logs.
`codeql.yml` captures Kotlin/Gradle and Swift/Xcode compilation and Clippy stderr, in addition
to cargo-deny, without changing tracing or advisory policy. Compiler stdout for SARIF stays in
`clippy.json`; the original JSON and captured logs are archived. Kotlin and Swift retain their
own check-output artifacts. Kotlin resolves its compile-classpath dependencies in a separate
captured step before CodeQL tracing, without compiling app/native sources there. Its traced build
remains mandatory and uses `--no-build-cache --rerun-tasks` so restored Gradle caches cannot skip
compiler extraction. The pinned Java setup action caches Gradle dependencies by build scripts,
wrapper/properties and verification metadata; dependency checksums and repository policy stay unchanged.
Rust converts and uploads SARIF only after successful diagnostic collection;
collector failure still fails the job and retains its JSON/logs without uploading empty SARIF.
Cargo-deny duplicate policy is checked through its `bans` subcommand.
Scheduled advisory-date validation uses the concise default and
archives its raw evidence. Workflow steps must not request `--raw` directly; nested stage bodies
own that internal flag. Data-producing steps are listed above.
`release-sizes.yml` and `reproducible.yml` retain measurement JSON and raw logs.

Verification includes real Rust test-binary failure status 101, subprocess and
signal failures, missing/invalid inventories, cleanup precedence, invalid CLI
arguments, nested frames, large raw logs and non-UTF-8 terminal display.
SDK-free fixtures execute the actual CodeQL workflow build commands with noisy fixture tools:
both streams are captured, exit status is preserved, and Clippy JSON remains byte-for-byte data.
Guards check every workflow for direct raw-mode bypasses and require mapped diagnostic policies
for literal workflow check labels and declared Python frontends. These fixtures verify dispatch and
file consumers; they do not stand in for
native builds. Existing native CI supplies platform proof. Changes to this
inventory require checking every Make target, script entry point and workflow
again, including data consumers. Output normalization does not establish that
an unrelated product, performance or release gate has passed.
