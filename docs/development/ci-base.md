# CI Base: Rust Core Pipeline

> **Status:** derived from `.github/workflows/ci-base.yml`, `tests/scripts/` and
> `tests/docker/compose.*.yml` on 2026-10-07. Nothing here was run for this document.
> For the overall matrix, the other workflows and the required-checks question, see
> [ci-matrix.md](ci-matrix.md).

`ci-base.yml` (name **rust**) is `workflow_call` only. Its single caller is `ci.yml` (job
`core`), so its checks show as `ci / core / quality`, `ci / core / build`, `ci / core / mutants` and
`ci / core / fuzz`. It has four jobs.

## Reproducible builds

Release check CLIs print one concise result and retain complete frontend logs.
Both `reproducible.yml` and `release-sizes.yml` select
`build/release-check-output` and include it in their evidence artifacts, along
with the existing JSON measurements and build logs. Add `--raw` to a release
checker for its direct diagnostic output; report-file consumers do not need it.

`tests/scripts/check-reproducible.py dyappd` (or `linux`) builds the release executable
twice with `--locked` in fresh independent Cargo target directories and compares
nonempty output SHA-256 hashes. It disables incremental builds and compiler
wrappers, remaps source and target paths, and fixes `SOURCE_DATE_EPOCH` to the
source commit time. The toolchain, source revision, lockfile hash, build logs and
executable hashes and byte counts are recorded in
`build/reproducible-<target>.json`. Native nightly reports provide measured
size evidence for that producer; they do not reuse the prepared-image budgets.

Run inside the prepared development image for `dyappd`, or the prepared Linux
image for `linux`, with this checkout mounted and a writable target directory.
An image without Git accepts `--revision <full-SHA> --source-date-epoch <seconds>`
together; obtain both values from the mounted checkout on the host. Linux release
builds also need a writable source copy: Tauri generates schema files beside its
manifest. Put that copy outside another Cargo workspace (for example `/build/`),
and ensure the image's Cargo registry sources are readable by the build user.
Each invocation retains both build trees and logs in `build/reproducible/`;
allow room for two complete release builds. On failure inspect the reported log
or compare the two executables; do not accept an absent output or reuse one
Cargo build directory for both runs. Compiler caches are intentionally bypassed.

This checks repeatability in the same toolchain, system libraries and environment;
it does not promise identical bytes across platforms or compiler versions.
`reproducible.yml` runs daily at 03:17 UTC and on manual dispatch, separately
from push/PR checks. It uses Rust 1.99.0 and ubuntu-24.04, skips Cargo build
caches, and uploads the reports and logs even on comparison failure. Its setup uses the
`rust-build` and `linux-build` profiles of `ci-setup.sh`: compiler, linker and build libraries,
without quality-tool release downloads, UI-test packages or extra Rust components.
The existing `rust` and `linux` check/test profiles keep their tools. This avoids failing a
release comparison on an unrelated quality-tool download; hash and size checks are unchanged. On
2026-10-15 two real release builds of each executable produced equal hashes
locally in the existing prepared images; this establishes C10 for the stated
same-environment scope. Nightly runner results remain independently observable.
Tests cover changed bytes, empty/missing files, a successful Cargo exit without
the second executable, and a failed build with host-supplied Git metadata.

The Android target runs on the host with the prepared `dyapp:android-test`
image. It exports the committed Git tree, pins the image by immutable ID, and
builds two copies in distinct source/output directories without network access.
Each copy starts with an empty Cargo target and Gradle project/user caches;
only the downloaded Gradle wrapper/modules and Cargo sources are reused.
Gradle task/build/configuration caches and Kotlin incremental compilation are
disabled. Release and comparison builds share epoch validation and compiler
path remapping in `android_release_environment.py`.

`check-reproducible.py android` validates APK/AAB structure and both native
ABIs, then compares raw unsigned APK/AAB hashes and every packaged `.so`.
It never strips signatures or normalizes ZIP metadata to conceal differences.
The JSON report records the source archive digest, immutable image ID, compiler,
commit/epoch, exit statuses and artifact hashes. Differences retain raw packages
and ZIP entry metadata/payload hashes in `difference.json`; an already-installed
diffoscope adds optional diagnostics. Reports/build logs and both packages are
uploaded even on failure. Android byte-for-byte reproducibility remains unproven;
resolving it is planned for v0.0.2 and does not block v0.0.1. The comparison and
nightly failure remain visible. Resume the investigation only after owner approval
and a fresh cost estimate. Two actual clean builds and a green nightly remain
necessary to claim reproducibility; fixture tests alone do not establish it.
APK hardening, signing and native runtime acceptance remain required for v0.0.1.
D8 is exercised; R8 is currently disabled in Gradle.

## Artifact size budgets

The release workflow registers `sticker-webp-build` with the quiet runner before invoking Cargo.
Compiler errors and source locations remain in its concise failure output and full captured log;
measurement and artifact upload run under the existing workflow conditions.

`tools/scripts/check-artifact-size.py <name> <file> --base <ancestor> --report <json>`
compares file bytes with `tests/scripts/artifact-sizes.json`. Exactly 5% growth passes;
one byte beyond the boundary needs a nonempty `Size-Increase: <reason>` commit
trailer inside `base..HEAD`. Use the actual change range; an older trailer does
not authorize later growth. Missing/empty files, unknown artifact names, invalid
budgets, shallow history and unavailable/non-ancestor revisions fail closed.
Reports include measured bytes, baseline environment, growth and exception reasons.

The inventory separates prepared-image and native Ubuntu release `dyappd`/Linux
baselines. Native measurements were refreshed in the
[2026-10-20 release comparison run](https://github.com/abbat/dyapp/actions/runs/39409444833):
both pairs matched byte-for-byte. Its `dyappd` size gate failed against the old budget after
6.51% growth; the inventory now records the measured size. The prepared-image `dyappd` size
was measured by local `make build` on `13a45c7`. The prepared-image Linux budget remains at
its last measured value: the current test image's Cargo source cache is unreadable by its
non-root runtime user, so a comparable Release build could not be made there. The native
Linux budget was measured again in the
[2026-10-25 scheduled run](https://github.com/abbat/dyapp/actions/runs/40176758307) after the
Secret Service backend of [ADR 0022](../decisions/0022-desktop-system-credential-storage.md)
grew the client by 44.8%. The device IPA and macOS ZIP budgets were measured again in the
[2026-10-25 release-sizes run](https://github.com/abbat/dyapp/actions/runs/40179680688): Swift 6
language mode with deployment targets below iOS 15 and macOS 12 embeds the back-deployed
`libswift_Concurrency.dylib` in the app, growing the IPA by 84.7% and the ZIP by 14.3%. The targets were then raised to
iOS 15 and macOS 12, which use the system runtime; the budgets were kept, not measured again.
The native Ubuntu, Android, IPA and macOS ZIP budgets were measured again on `6d705f8b`, in the
[2026-10-27 reproducible run](https://github.com/abbat/dyapp/actions/runs/40477943040) and
[release-sizes run](https://github.com/abbat/dyapp/actions/runs/40484057583), after a week of
client growth: the Linux app links the node library of
[ADR 0030](../decisions/0030-desktop-full-node.md) (+172%), the ZIP grew by 131%, the APK by 77%, the
IPA by 41% and `dyappd` by 7.7%. Most of the mobile and macOS growth came when the FFI core began to link the client and the
libp2p swarm (SQLite, OpenMLS, libp2p, then relay and hole punching); the macOS ZIP carries
two architectures, so it grows twice as fast. The APK also packaged an unstripped core and two
unused `libif_watch-*.so` copies: the release build now strips the core and excludes them.
The native Ubuntu, Windows, Android, IPA and prior SwiftUI macOS ZIP budgets were recorded from
`47c17300`, in the
[2026-10-31 reproducible run](https://github.com/abbat/dyapp/actions/runs/41191897049) and
[release-sizes run](https://github.com/abbat/dyapp/actions/runs/41191895390), with 10% headroom
above each measured size, so routine growth does not fail the nightly gate; the 5% tolerance
applies on top. Against the old budgets the Windows EXE grew by 235.6% since its 2026-10-20
baseline, as it began to link the client core and libp2p; Linux by 18.4%, the IPA by 8.2%, the
ZIP by 7.8% and `dyappd` by 0.2%, while the APK fell by 15.3% and the AAB by 4.1%.
The universal Tauri macOS ZIP was measured at 31,143,613 bytes on `77981508` in the
[2026-11-10 native release run](https://github.com/abbat/dyapp/actions/runs/42804780601).
It replaced the SwiftUI budget after the shared desktop and embedded-node migration (+41.13%).
The measurement had no added headroom; subsequent builds retained the same 5% gate.
The Windows EXE baseline is 40,073,728 bytes, measured on `56deca3a` in the
[2026-11-20 release run](https://github.com/abbat/dyapp/actions/runs/44741192593).
It grew 5.19% from the 2026-11-11 measurement across Windows toast/network-cost integration and
shared client-core additions. The release build and production-asset check passed; individual
symbol contributions were not measured. This records the exact CI size without extra headroom;
the 5% threshold and fail-closed checks remain unchanged.
The native Ubuntu Linux baseline was measured at 60,733,256 bytes on `f2945217` in the
[2026-11-23 reproducible run](https://github.com/abbat/dyapp/actions/runs/45178420402).
Both clean builds matched byte-for-byte; only the size gate rejected 5.44% growth during shared
client-core and native API development. This records the exact CI size without extra headroom;
the 5% threshold and fail-closed checks remain unchanged.
The macOS ZIP and iOS IPA baselines now record 32,936,665 and 12,414,436 bytes from `afc286c3` in the
[2026-11-23 unsigned release run](https://github.com/abbat/dyapp/actions/runs/45138013897).
Build, packaging and hardening passed; the size gate rejected 5.76% and 6.15% growth since their
previous measurements during shared client-core/native API development. Individual symbol
contributions were not measured. The maintainer approved these exact measurements without extra
headroom; the checker, 5% tolerance and signed-release requirements stay unchanged.
`reproducible.yml` checks the real first output of each verified pair against its
matching Ubuntu baseline, and archives `artifact-size-<target>.json`. Scheduled
and manual runs use the single source commit range `HEAD^..HEAD`, recorded as
full SHAs; an exception in an older commit cannot authorize new growth. Update
the reviewed budget for a lasting increase rather than relying on an old trailer.

Use the same environment and profile for each named artifact; a new producer
needs a separate measured baseline. The checker never edits budgets. Lower them
after reductions; increasing a budget weakens a check and is governed by
[A6](code-quality.md#trigger-list). Every delivery still runs the local A6 gate;
a hatch in a trigger path needs closed quorum proof, not only a reason.

`tools/scripts/report-artifact-size.py` collects bytes, SHA-256, source revision,
Rust compiler and platform without claiming that a budget passed. Missing/empty
files or unavailable provenance fail. `release-sizes.yml` schedules a native
Windows 2022 unsigned Release EXE producer at 04:17 UTC and on manual dispatch;
it archives `release-size-windows.json` and `artifact-size-windows.json`.
The Windows gate uses the measured unsigned EXE baseline from the successful
[native producer run](https://github.com/abbat/dyapp/actions/runs/39409459725),
with the exact `HEAD^..HEAD` source range. Push/debug smoke CI is separate.
Apple jobs in the same workflow request unsigned iOS device and universal macOS
Release packages with optimized Rust core libraries. They archive measurement
JSON, Xcode version, actual package size-gate reports and captured logs. Distinct
unsigned device IPA and universal macOS ZIP baselines come from the
[2026-10-20 native producer run](https://github.com/abbat/dyapp/actions/runs/39458581481) on
`9e6c832`: both packages built, then failed the old budgets after about 49% growth from the
MLS encryption core (openmls and its crypto provider), so the inventory records the measured
sizes ([producer details](build.md#unsigned-apple-release-packages)).

The Android job builds the `dyapp:android-test` image (service `android-release`), runs the
[offline Release runner](build.md#unsigned-android-release) in it without network,
and gates the verified unsigned APK and AAB against baselines measured in the same
image. The unsigned two-ABI APK baseline is 75,581,915 bytes, measured on `432df82e` with
AGP 9.5.1, NDK 29 and Rust 1.99 in the
[2026-11-21 release-size run](https://github.com/abbat/dyapp/actions/runs/44888433545).
It uses the exact measured size without headroom; the 5% rule remains unchanged. The AAB baseline
is 32,055,659 bytes, measured on `a575061f` with the same AGP 9.5.1/NDK 29/Rust 1.99 environment
in the [2026-11-22 run](https://github.com/abbat/dyapp/actions/runs/45038154877).
Its package-verification manifest and measurement agree on bytes and SHA-256. The APK baseline
stays unchanged; neither record adds a growth exception or raises the 5% tolerance.
The job archives the build log, `packages.json`, `release-size-android-<kind>.json` and
`artifact-size-android-<kind>.json`.

Auxiliary Python lint, dependency audit, advisory Rust analysis and Windows
release compilation also use the shared concise runner. Their full logs are
uploaded as `python-check-output`, `audit-check-output`,
`analysis-check-output` and in the existing release-size artifact. Advisory
`continue-on-error` policies are unchanged. SBOM, Clippy JSON/SARIF and the
unsafe-location listing remain data outputs for their report consumers.

## Jobs

All jobs run directly on the runner, without Docker. Every check is a step of
`tests/scripts/rust-check.sh`, the same script the dev image runs locally
([Running locally](#running-locally)). All jobs set `CARGO_INCREMENTAL=0`,
`CARGO_PROFILE_DEV_DEBUG=0`, `CXXFLAGS=-g0` and `RUST_BACKTRACE=1`. Each job begins with
`tools/scripts/ci-setup.sh rust`, which retries pinned tool downloads on transient failures,
including nonstandard HTTP errors from GitHub release assets, and:

- installs the apt packages that mirror `tools/docker/Dockerfile.dev`: build tools, clang,
  protobuf-compiler, libssl-dev, flake8, PyYAML and shellcheck;
- installs Ruff 0.17.2 and isolated mypy 2.4.0 libraries/stubs through the shared checksum-verified
  Python installers, using `tools/python-types/requirements.json` for the runner's Python ABI.
  Each type-check dependency download allows at most three transport attempts with a fresh
  60-second connection/read timeout. Only connection resets/timeouts and HTTP 408/500/502/503/504
  retry; permanent HTTP, throttling and certificate failures remain errors. Failed responses close
  before retry, and unchanged size/SHA-256 validation runs after transfer without retrying bad bytes;
- copies `actionlint` 1.7.12 and `gitleaks` 8.30.1 out of their official images, pinned to the
  digests `tools/docker/Dockerfile.dev` uses;
- downloads the `typos` 1.50.3, `taplo` 0.10.0, `cargo-shear` 1.14.0, SwiftLint 0.65.1,
  detekt 1.23.8, zizmor 1.30.1, age 1.3.2, Biome 2.6.3, rumdl 0.3.1, hadolint 2.15.1,
  buf 1.75.0 and Hawk 0.1.17
  release files and checks them against the sha256 sums
  `tools/docker/Dockerfile.dev` uses (detekt runs on the runner's Java; the dev image installs
  OpenJDK 21; `age` and `age-keygen` serve the real-age backup preflight test);
- installs toolchain 1.99.0 with rustfmt, clippy and llvm-tools, and exports
  `RUSTUP_TOOLCHAIN`.

In the build job `taiki-e/install-action` then installs the pinned cargo-llvm-cov and
cargo-deny. `Swatinem/rust-cache` caches the dependency builds per job; only `main` saves them
(`save-if`), other branches restore the `main` copy. Cargo steps run online
with `--locked`.

Every action in every workflow, GitHub's own included, is pinned to a commit SHA with the release
in a comment (`uses: owner/action@<sha> # v1.2.3`). Workflows without a job that writes default
the token to `contents: read`.

Dependabot (`.github/dependabot.yml`) opens version-update PRs weekly for GitHub Actions, Cargo
(the root workspace, `clients/linux`, `clients/windows`, `tests/fuzz`), Gradle (`clients/android`) and the Dockerfiles in
`tests/docker/` and `tools/docker/`. It waits 14 days after a release ([dependency age](code-quality.md#dependency-age)), groups minor and
patch updates into one PR per ecosystem and moves all `libp2p*` crates in one PR, majors included. Cargo ignores
libc 0.2.190 (`nix` fails to build for iOS against it), argon2 0.6+ (it needs blake2 0.11,
while snow in libp2p noise still pins 0.10), and aes-gcm 0.11+ (snow and webrtc still require
RustCrypto 0.10); the latter two introduce duplicates rejected by `cargo deny`. It also skips
minor and major sysinfo updates: the Windows client reuses the version libp2p locks
([ADR 0035](../decisions/0035-windows-free-disk-space.md)). Review these
temporary ignores when the upstream dependencies move. Dependabot also applies these version
ignores to security-update PRs for the excluded versions. A Gradle PR needs its
[verification metadata](build.md#gradle-dependency-verification) regenerated. Vulnerability alerts and Dependabot
security updates are enabled in the repository settings; eligible security PRs skip the schedule
and the wait. GitHub secret scanning and repository push protection are also enabled. Push
protection checks supported secret patterns before accepting a push; a contributor may bypass a
block, which creates an alert. The local and CI `gitleaks` history scan below is a separate check.

### `quality` → **quality**

This job runs on ubuntu-24.04 with a 60-minute timeout and a full-history checkout
(`fetch-depth: 0`). After setup and a `cargo fetch` of every tracked `Cargo.lock` it runs
`rust-check.sh quality`, which runs these checks in order:

| Check | Command |
|-------|---------|
| Small batches | `tests/scripts/check-batches.py`: [A4](code-quality.md#small-batches), at most 400 changed text lines per commit or a justified `Large-Change:` trailer; JSON counts and exception reasons uploaded as `commit-batches`, including on failure |
| Repository rules | `tests/scripts/check-repository.py`: whitespace, conflict markers, valid JSON/YAML, every workflow sets top-level `permissions:`, relative Markdown links and their anchors resolve, every file under `docs/` is reachable by links from `docs/README.md`, `AGENTS.md` at most 80 lines, [size budgets](code-quality.md#size-budgets), no tracker IDs, [commit messages](code-quality.md#commit-messages) |
| Dependency age | `tests/scripts/check-dependency-age.py`: no crates.io version younger than 14 days in a tracked `Cargo.lock` ([dependency age](code-quality.md#dependency-age)) |
| Advisory review dates | `tests/scripts/check-advisory-ignores.py`: every advisory ignore in `deny.toml` ends its reason in `review by YYYY-MM-DD (issue #N)`, every `osv-scanner.toml` entry has `ignoreUntil`, no date is more than 90 days ahead, and `.cargo/audit.toml` ignores exactly the `deny.toml` ids; expired dates do not fail here ([advisory ignores](code-quality.md#advisory-ignores)) |
| Trigger list | `tests/scripts/triggers.py`: every glob of the [trigger list](code-quality.md#trigger-list) matches a tracked file |
| Docs with the code | `tests/scripts/docs-sync.py`: commits since the push or PR base that change a config key, CLI flag, public API or Make target also change `docs/` ([rules](code-quality.md#docs-change-with-the-code)) |
| Workflow lint | `actionlint` |
| Workflow security | `zizmor --offline .github`: template injection, persisted checkout credentials, excessive permissions and the other offline audits; settings in `.github/zizmor.yml` |
| Secret scan | `gitleaks git --redact --verbose` (redacted finding locations reach bounded diagnostics): the whole git history; known false positives in `.gitleaksignore`, or `gitleaks:allow` on the line; lockfile `libcrux-secrets` dependency-name matches use exact commit/path/line fingerprints, including macOS |
| Spelling | `typos`: the tracked source tree; allowed words in `_typos.toml` |
| TOML format | `taplo fmt --check`: every `*.toml`, style in `.taplo.toml` (4-space indent, 100 columns) |
| Web lint | `biome check --error-on-warnings clients/desktop clients/android/prototype`: JavaScript, HTML and CSS lint and formatting; rules in `biome.jsonc` ([linting](linting.md#web-biomejsonc)) |
| Markdown lint | `rumdl check .`; rules in `.rumdl.toml` ([linting](linting.md#markdown-rumdltoml)) |
| Dockerfile lint | `hadolint tools/docker/Dockerfile.* tests/docker/Dockerfile.*`; rules in `.hadolint.yaml` ([linting](linting.md#dockerfiles-hadolintyaml)) |
| Protobuf lint | `buf lint proto`; rules in `proto/buf.yaml` ([linting](linting.md#protobuf-protobufyaml)) |
| Shell lint | `shellcheck tests/scripts/*.sh tools/scripts/*.sh tools/build-scripts/*.sh` |
| Python tests | `python3 -m unittest discover -s tests` |
| Python lint | `rust-check.sh python-check`: Ruff format, flake8, strict mypy for every source/local stub, and exact `noqa` validation |
| Swift lint and format | SwiftLint strict plus `tests/scripts/swift-format.sh lint` (pinned official formatter container on CI) |
| Kotlin lint | detekt CLI: `--config detekt.yml --input clients/android --build-upon-default-config` |
| Format | Cargo fmt for workspace, native and tool manifests; `desktop-rust-format.py check` explicitly checks the shared desktop Rust reached through `include!` |
| Unused dependencies | `rust-check.sh unused-dependencies`: `cargo shear` from the directory of every tracked `Cargo.lock`, with normal, dev and build dependencies checked against the imports; a false positive goes to `[package.metadata.cargo-shear] ignored` |
| Lint | `check-rust-complexity.py`: strict all-feature/all-target workspace Clippy, 15/50/5 function limits with exact shrinking legacy budgets; `missing_docs` is denied ([B9](code-quality.md#public-api-documentation)). Raw metadata, diagnostics and parser reports stay under `build/complexity/`. `COMPLEXITY_BASE` binds budget changes to the push or PR base. |
| Explicit panic budgets | `tests/scripts/check-panics.py`: [B8](code-quality.md#explicit-panic-budgets), non-test workspace Clippy `unwrap_used`/`expect_used`/`panic` and `arithmetic_side_effects` counts; JSON artifact `panic-budgets` when the checker ran |
| Direct clock reads | `tests/scripts/check-clock.py`: bootstrap production code reads time through `rust/bootstrap/src/clock.rs`; per-file budgets of `Instant::now`/`SystemTime::now`/`Utc::now` outside test modules may only shrink |
| Untrusted input inventory | `tests/scripts/check-untrusted-inputs.py`: every scanned decoder, P2P event, Tauri command and UniFFI byte/string input has a current guard row in `docs/security/untrusted-inputs.csv`; stale rows and removed guards fail ([contract](../security/threat-model.md#input-inventory)) |
| Rust API docs | `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --all-features --locked --no-deps` |

Quality/security commands use the [shared output contract](code-quality.md#check-output):
one `OK` per command or `FAIL`/`FIX`/`DETAILS`, with full raw command logs uploaded
as `quality-check-output` / `core-check-output` from `build/rust-check-output`. The quality job also uploads the Hawk JSON report and
compiler log as `unused-public-apis`; the shared `unused-public` stage rejects new unclassified
public APIs and stale annotations without removing retained core code.
Existing JSON budget/artifact schemas remain unchanged. Database revision output from the
local offline security setup is kept in its raw log.

`quality` does not execute Rust test binaries: Hawk compiles test and doctest targets for
analysis, while `core` runs the tests. Locally `make test` executes them.

### `core` → **build**

This job runs on ubuntu-24.04 with a 60-minute timeout and a full-history checkout
(`fetch-depth: 0`, for the changed-line coverage diff). Setup installs cargo-llvm-cov 0.9.1,
cargo-deny 0.20.2 and cargo-nextest 0.9.148. The instrumented target (without debuginfo) fits the
runner's free disk, so there is no `free disk` step: deleting the preinstalled SDKs took about 5
minutes.

The workspace is compiled **once**, with coverage instrumentation. The `cov-*` steps and
`network` re-derive the same environment from `cargo llvm-cov show-env`, with target dir
`build/llvm-cov-target`, which is also the directory rust-cache keeps. `cov-build` builds with
`cargo test --no-run`, which has the same unit graph as `cargo test`, so the test step rebuilds
nothing.

| Step | `rust-check.sh` step | What it runs |
|------|----------------------|--------------|
| build | `cov-build` | `cargo llvm-cov clean --workspace`; `cargo test --workspace --all-features --locked --no-run` |
| tests | `cov-test` | `cargo nextest run` and `cargo test --doc` on that build; [flaky tests](../testing/README.md#flaky-tests) |
| coverage | `cov-report` | `cargo llvm-cov report` → `build/coverage/coverage.{json,lcov,txt}` + `check_coverage.py` with `COVERAGE_BASE` = the PR base or `github.event.before` (gate: [Coverage policy](../testing/README.md#coverage-policy)) |
| coverage upload (`if: always()`) | — | `upload-artifact`: artifact **`rust-workspace-coverage`**; `if-no-files-found: error` |
| deny | `security` | `cargo deny --locked --manifest-path <manifest> --config deny.toml check advisories bans licenses sources` for every tracked `Cargo.lock`; it fetches the advisory DB at run time |
| network | `network` | reuses `dyapp-bootstrap`'s `dyappd`, also the client, from the build step (`cargo test` builds it for the bootstrap integration tests). `network-test.py --local` then starts three `dyappd` processes on TCP and QUIC `127.0.0.1:7071`–`:7073`, each with its own storage and its listen addresses as external (`DYAPPD_LISTEN`, `DYAPPD_EXTERNAL`, `DYAPPD_STORAGE_DIR`); the second and third use the first as seed, the third allows 5 requests per second. Through the client commands it checks `info`, publishes a signed profile over TCP and reads it back over QUIC, expects `STALE` on replay, checks that the stores are independent, the mailbox round trip and that a watching fetch gets the next envelope pushed; then that a DHT lookup through the third node finds all three, that every replica holder serves the profile, that an ack on one mailbox replica node clears the envelope on all of them, that an envelope put to one replica node reaches another after a watching fetch there, that a flood of 15 gets on the third node gets the burst answered and the rest `RATE_LIMITED`, and, after stopping the second node, that new replicas skip it. It also checks the deny list (a listed mailbox and IP group refused after SIGHUP, the first node's shared list received by the third), that restarted nodes keep their peer ID and that SIGHUP's `node state` line shows nothing pending once the nodes idle |

`core` does not run a release build; `make build` runs `tools/scripts/build-rust.sh`
(`cargo build --release`).

**Scope:** build and test Cargo steps use `--workspace`, which covers all 8 crates (`bootstrap`,
`client`, `ffi`, `identity`, `messaging`, `p2p-net`, `profile`, `video`). Dependency checks also
enumerate the separate Linux, macOS, Windows, fuzz and rust-functions lockfiles.

**Freshness:** in CI, `deny` fetches the current advisory DB. The local dev image instead uses
the snapshot taken when the image was built, offline with `--frozen`. `cargo audit --file` covers
the same tracked inventory in `security.yml` ([ci-matrix.md](ci-matrix.md#other-workflows)).

### `mutants` → **mutants**

Practice B2 ([mutation testing](../testing/README.md#mutation-testing)). This job runs on
ubuntu-24.04 with a 120-minute timeout and a full-history checkout. Setup installs
cargo-mutants 27.1.0. Step `mutants` runs `rust-check.sh mutants` with `MUTANTS_BASE` = the PR
base or `github.event.before` (`origin/main` when that commit is absent): every mutant in the changed Rust code must be caught. Artifact
**`mutants-diff`** (`if: always()`) keeps the diff and the outcome lists. The weekly full run is
`mutants.yml` ([ci-matrix.md](ci-matrix.md#other-workflows)). Its 32 shards use deterministic
round-robin assignment to distribute slow packages across runners, with at most four simultaneous
shards so a full campaign cannot occupy all ordinary CI capacity. Each shard retains two workers,
the six-hour job limit and `rust-build` setup without unrelated quality-tool downloads.
All shards still contribute to the unchanged aggregate score and invariant gates.

### `fuzz` → **fuzz**

Practice B4 ([fuzzing](../testing/README.md#fuzzing)). This job runs on ubuntu-24.04 with a
45-minute timeout, covering the sequential one-minute targets and compilation headroom. Both push
and nightly fuzz jobs use `rust-build` setup, retaining compiler,
linker and build libraries without downloading unrelated quality/UI tools. The separate pinned
setup installs cargo-fuzz 0.13.2; rust-cache keeps `build/fuzz`. Step `fuzz`
runs `rust-check.sh fuzz`: every target for 60 seconds, its saved corpus first. On failure the
artifact **`fuzz-crashes`** keeps the crash inputs and the raw check logs. The nightly hour per target is `fuzz.yml`;
its matrix is tested for exact equality with the targets declared in `tests/fuzz/Cargo.toml`
([ci-matrix.md](ci-matrix.md#other-workflows)).

## What is not here

- **MSRV job:** none. The pinned toolchain equals the declared `rust-version`
  ([ci-matrix.md](ci-matrix.md#msrv)).
- **OS / toolchain matrix:** none. Rust core runs only on Linux with 1.99.0; there is no
  macOS/Windows or beta/nightly core build.
- **Release artifacts and codecov:** none. The only artifact is the coverage report.
- **Cross-compiling mobile targets** (`aarch64-apple-ios`, Android ABIs): none
  ([build.md](build.md)).

## Running locally

Locally the same `rust-check.sh` steps run offline in the hardened dev container: no network,
read-only, `cap_drop: ALL`, the host user's UID/GID. The entrypoint `rust-command-in-container.sh` checks the
isolation first.

```bash
bash tests/scripts/docker-test.sh prepare     # once, online
bash tests/scripts/docker-test.sh quality     # rust-check.sh quality
make build
bash tests/scripts/docker-test.sh test
bash tests/scripts/docker-test.sh coverage    # cov-build + cov-test + cov-report
make mutants                            # rust-check.sh mutants, against origin/main
make fuzz                               # rust-check.sh fuzz, 60 s per target
bash tests/scripts/docker-test.sh security
bash tests/scripts/docker-test.sh network-prepare && bash tests/scripts/docker-test.sh network  # three node containers
bash tests/scripts/docker-test.sh all         # all of the above + tests/scripts/ui-test.sh all
```

## Related

- [ci-matrix.md](ci-matrix.md): `ci.yml` entry point, platform jobs, other workflows, required checks.
- [Docker testing](../testing/docker.md).
- [Coverage policy](../testing/README.md#coverage-policy).
