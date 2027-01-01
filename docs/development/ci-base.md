# CI Base: Rust Core Pipeline

> **Status:** derived from `.github/workflows/ci-base.yml`, `tests/scripts/` and
> `tests/docker/compose.*.yml` on 2026-10-07. Nothing here was run for this document.
> For the overall matrix, the other workflows and the required-checks question, see
> [ci-matrix.md](ci-matrix.md).

`ci-base.yml` (name **rust**) is `workflow_call` only. Its single caller is `ci.yml` (job
`core`), so its checks show as `ci / core / quality`, `ci / core / build`, `ci / core / mutants` and
`ci / core / fuzz`. It has four jobs.

Core quality and the trusted PR guard fetch actionlint from its official Linux x86-64 release.
Both use bounded retries and check the pinned archive SHA-256 before extraction. The PR guard
keeps the fetch in the workflow because the trusted base checkout may predate the fetch helper.
The local dev image uses its own digest-pinned image for the same actionlint version.

## Reproducible builds

Release check CLIs print one concise result and retain complete frontend logs.
Both `reproducible.yml` and `release-sizes.yml` select
`build/release-check-output` and include it in their evidence artifacts, along
with the existing JSON measurements and build logs. Add `--raw` to a release
checker for its direct diagnostic output; report-file consumers do not need it.
Apple producer checkouts use `fetch-depth: 0`: the artifact-size gate validates baseline ancestry,
and a shallow parent-only checkout stops before the reproducibility comparison.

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
The Apple matrix builds the same commit on two fresh macos-15 runners per platform with the
native release producer and no compiler cache. It compares SHA-256 for the macOS universal ZIP,
iOS unsigned IPA, and iOS Rust static archive. Both replicas must provide nonempty artifacts.
A changed ZIP or IPA report lists the members
whose contents differ. The packager sorts members and fixes ZIP timestamps, and macOS ad-hoc
signing disables the signing timestamp. Build logs and Xcode versions are retained per runner.
The Apple workflows also retain `core-build.log` if iOS Rust or Swift binding preparation fails
before packaging starts.

Windows release builds and the Rust core linked into the iOS Release app optimize for size.
Windows also strips symbols from the executable. Verify the effect against the existing
artifact budgets in the native `release-sizes` workflow.

The Windows matrix uses two fresh Windows Server 2022 runners with the locked release build
and portable packager. MSVC links with `/Brepro` to avoid wall-clock timestamps in the PE,
and the portable packager gives ZIP members fixed timestamps. The comparison records SHA-256
for both the ZIP and EXE, plus changed ZIP members when their contents differ.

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
the second executable, and a failed build with host-supplied Git metadata. The
iOS, macOS and Windows comparison reports list missing replica inputs before
checking archive or executable hashes. The macOS Release builder requests Xcode's
`-reproducible` linker mode for the final arm64 executable and uses
`-objc_stubs_small` to route Objective-C selector stubs through a shared dispatch
stub. The shared stub avoids repeating the `_objc_msgSend` GOT load in each
selector stub. The Intel build and debug builds use the default stub mode.
The nightly comparison still requires identical bytes from both clean builds.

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
A manual `reproducible` run with `android_link_maps=true` runs only the Android pair.
Each producer archives one linker map per ABI and hashes the JNI libraries staged for Gradle.
Compare the staged hashes with the APK/AAB member hashes and use the maps to locate the inputs
that contributed the differing ELF sections. These hashes cover the linker-stripped output
before packaging. The workflow retains its exact-byte comparison and release flags.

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
Windows Release and the iOS Rust Release core use size optimization (`z`),
whole-program LTO and one codegen unit. The iOS app also optimizes Swift code for size.

### Why

The nightly release-size comparison checks the final EXE and IPA. Optimizing across
crate boundaries and using a single codegen unit can eliminate more duplicate code
at the cost of longer Release builds. Debug builds use their existing settings.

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
Secret Service backend of [desktop identity storage](desktop-identity-storage.md#why-the-app-probes-each-credential-provider)
grew the client by 44.8%. The device IPA and macOS ZIP budgets were measured again in the
[2026-10-25 release-sizes run](https://github.com/abbat/dyapp/actions/runs/40179680688): Swift 6
language mode with deployment targets below iOS 15 and macOS 12 embeds the back-deployed
`libswift_Concurrency.dylib` in the app, growing the IPA by 84.7% and the ZIP by 14.3%. The targets were then raised to
iOS 15 and macOS 12, which use the system runtime; the budgets were kept, not measured again.
The native Ubuntu, Android, IPA and macOS ZIP budgets were measured again on `6d705f8b`, in the
[2026-10-27 reproducible run](https://github.com/abbat/dyapp/actions/runs/40477943040) and
[release-sizes run](https://github.com/abbat/dyapp/actions/runs/40484057583), after a week of
client growth: the Linux app links the node library of
[embedded node](../design/desktop-runtime-lifecycle.md#why-the-desktop-node-runs-in-the-app) (+172%), the ZIP grew by 131%, the APK by 77%, the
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
The native Ubuntu Linux baseline was measured again at 65,191,336 bytes on `0ce014d0` in the
[2026-12-31 reproducible run](https://github.com/abbat/dyapp/actions/runs/52950308693).
Both clean builds matched byte-for-byte; only the size gate rejected 7.34% growth from the
November baseline during subsequent client-core and native API development. This records the
exact CI size without extra headroom; the 5% threshold and fail-closed checks remain unchanged.
The macOS ZIP baseline was measured again at 35,104,644 bytes on `8dd5ab86` in the
[2026-12-31 release-sizes run](https://github.com/abbat/dyapp/actions/runs/52963865719).
Build, packaging, hardening and measurement passed; only the size gate rejected 6.58%
growth from the November baseline. The previous green run measured 34,264,646 bytes on
27 December, so the lasting increase crossed 5% during subsequent client-core and native
API development. This records the exact CI size without extra headroom; the 5% threshold
and fail-closed checks remain unchanged.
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

## Pull request job selection

Draft PRs skip automatic jobs. Open, reopen and synchronize events for existing
drafts use a separate concurrency group so they cannot cancel a Ready run even
when GitHub queues the events out of order. Moving a PR back to draft shares
the active group and cancels its automatic run. Marking it Ready for review runs the checks selected for the
current diff, as do subsequent pushes while the PR is ready. Main and tag
pushes keep their existing coverage. Feature-branch pushes use the PR event
for CodeQL, Python lint and security, so a separate push run cannot start
those checks for a draft. Use the existing manual `ci` workflow on the draft
branch for early feedback.

CodeQL, Python lint and security audit/SBOM use the same candidate-tree diff as
the main CI planner. Markdown-only PRs skip these analyses. PR guard changes
run CodeQL for Python and Actions plus Python lint. Swift-only and Android Kotlin/Java-only
PRs select their respective CodeQL build. Desktop smoke runner Python files select Python
CodeQL and lint, and desktop smoke JavaScript selects JavaScript/TypeScript CodeQL.
Changes outside these known groups select all auxiliary checks, and mixed known changes
select the union of their groups. Pushes
(including tags), scheduled runs and ordinary manual runs keep the full selection for the
workflows that already handle those events. The CodeQL input `cold_kotlin_cache=true` selects
only Kotlin, with a new Gradle user home and dependency cache restoration disabled.
The manual `ci` input `readme_capture=true` runs only
the Linux smoke and Android APK producers, with its own concurrency group and `README capture`
summary. Commit batch policy and PR guard check every applicable PR.

The planner compares the complete merge candidate tree with its first parent and treats a rename as
a removal and an addition. Every ready PR runs repository and Markdown checks in the planner before
the platform jobs get runners. Changes confined to `README.md`, `.github/SECURITY.md`,
`.github/PULL_REQUEST_TEMPLATE.md`, or Markdown under `docs/` run those checks and the applicable
PR policy jobs. The repository check uses locked web lint dependencies to validate Desktop
translation references. A diff confined to those documents and the PR guard script or its test
also runs the guard regressions there. The separate trusted-base PR guard checks PR policy.

For iOS Swift, Android app Kotlin or Java, and the exact platform scripts listed in
`tools/scripts/ci-pr-scope.py`, CI runs the affected native job groups. Changes under
`clients/desktop/ui-tests/` and the listed shared desktop smoke runner files select Linux,
macOS and Windows. Mixed platform diffs run the union. These PRs also run core checks, which cover Markdown and guard regressions.
Paths in the Linux, macOS and Windows client crates select their own native lane.
Shared Desktop entry, locale and IPC paths, their smoke coverage and the untrusted-input
inventory select the three Desktop lanes. A Linux-only context menu implementation selects
Linux when its diff has no shared Desktop inputs. Desktop Rust selects Rust analysis and
CodeQL, native crate manifests and locks also select audit/SBOM, and Desktop JavaScript and
CSS select JavaScript/TypeScript CodeQL. Shared Rust and unknown paths still select full CI.
The macOS bundle regression and builder select macOS and Python checks; the standalone
Android container test driver selects the Android build and emulator lanes. These
narrow rules apply to the named inputs, with mixed diffs taking the union.
The named Desktop and Android prototype inputs and capture helpers select Core quality and the
applicable JavaScript/TypeScript or Python checks. Core quality checks both prototype sources and
runs the layout and capture unit fixtures. Rendered review evidence comes from the manual
`prototype-review` workflow on the matching source. Capture the affected prototype platform, and
review both Desktop and Android when a shared capture input changes.

The named Python planner and test inputs select Core quality and Python checks. The main planner
runs its selector and result regressions on changes to those inputs even when its output omits Core.
The named iOS runner inputs add the iOS build and simulator shards. The enumerated Rust test modules and their
fixture paths select Core quality and build, Rust CodeQL and Rust analysis. The workspace Core
build runs those Rust tests. Their `cfg(test)` modules and historical fixtures are outside the
differential production mutant and fuzz target inputs.

The Core planner selects quality, build, differential mutants and fuzz independently. The reusable
workflow checks each child's result against that plan. A selected job must succeed, and an
unselected job must report a skip. Mixed diffs take the union of affected risks. Shared production
inputs, unclassified paths, empty diffs, and non-PR runs retain the full selection.

The PR planners verify that the checkout equals the event's `GITHUB_SHA` and is a
two-parent merge with the event's PR head as its second parent. The event's base must
be the first parent or its ancestor. The planners classify the change to the tested tree from
that first parent. They report the actual base, head,
and merge SHAs, plus the event base when it has advanced. Follow the
[merge review steps](pr-review.md#ci-evidence-before-merging) to check the receipt
against the current target branch.

### Why

GitHub can advance the target branch before generating the pinned merge candidate. The ancestry
check admits that candidate while recording the base under test. Comparing the tested trees keeps
a patch already present on the target branch out of the platform selection. Core quality covers
source and fixture checks for the named prototype paths. The actual screenshots and geometry
come from the existing capture workflow, with far less unrelated application work.

The `required` check verifies the planner and its selected lightweight checks succeeded and
each job group has the expected result. A selected group must succeed. An unselected group
must be explicitly skipped.

## Jobs

The [reusable core workflow](../../.github/workflows/ci-base.yml) defines the jobs and artifacts.
[Runner setup](../../tools/scripts/ci-setup.sh) aligns native CI with the local dev image.
Pinned tool downloads retry transient failures while checksum mismatches fail immediately.
Hosted Docker jobs acquire the same digest-pinned BuildKit image from Docker Hub or its public
Google mirror. A failed pull gets a bounded retry from each registry. The selected image
starts the existing Docker container driver and retains GHA cache import and export settings.
The Android visual and Gradle verification dispatch workflows use separate source
checkouts and keep their existing builder setup.
Native Ubuntu setup uses the runner's signed Ubuntu sources for both package index
refresh and installation, without consulting the runner's third-party repositories.
[Dependency update policy](code-quality.md#dependency-age) explains the cooldown.

### `quality` → **quality**

The [quality stage](../../tests/scripts/rust-check.sh) applies repository and language checks
to the hosted build. Full history is needed for the secret scan and commit-range gates.
Hawk compiles test and doctest targets for public API analysis. The core build executes
the test binaries. See the [output contract](code-quality.md#check-output) for diagnostics.

### `core` → **build**

The coverage and network stages share one instrumented build. The target fits on the runner
without deleting its preinstalled SDKs. The [coverage policy](../testing/README.md#coverage-policy)
describes the changed-line gate. In CI the dependency check fetches the current advisory database.
The local dev image uses its offline snapshot. See the
[dependency checks](code-quality.md#dependency-checks-cargo-deny).

### `mutants` → **mutants**

The runner installs the pinned `cargo-nextest` alongside `cargo-mutants` because
`.cargo/mutants.toml` selects nextest for the baseline and mutant test runs. Each full-campaign
shard retains `outcomes.json` and the unmutated `log/baseline.log` in its artifact, including when
the baseline fails before any mutant is tested.

The push and PR gate covers changed Rust code. The weekly campaign distributes the full suite
across a bounded number of runners so ordinary CI retains capacity. See the
[mutation testing policy](../testing/README.md#mutation-testing).

### `fuzz` → **fuzz**

The short push and PR run exercises the saved corpus. The nightly matrix is checked against
the targets declared in [the fuzz manifest](../../tests/fuzz/Cargo.toml). See the
[fuzzing policy](../testing/README.md#fuzzing).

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

See the [local testing targets](../testing/docker.md) and the
[Docker test driver](../../tests/scripts/docker-test.sh) for available commands.

## Related

- [ci-matrix.md](ci-matrix.md): `ci.yml` entry point, platform jobs, other workflows, required checks.
- [Docker testing](../testing/docker.md).
- [Coverage policy](../testing/README.md#coverage-policy).
