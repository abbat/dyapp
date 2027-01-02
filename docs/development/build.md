# Build Scripts (Cross-Compilation)

> **Status:** the scripts in `tools/build-scripts/` cross-compile Rust crates,
> but **none produces a library an app can load**. They do not build the FFI
> crate, do not create an XCFramework or AAR, and do not produce a web module.
> Cross-compiled crates are not an installable application. This page states
> what each script actually does; the packaging that is missing is in
> [FFI bindings](ffi-bindings.md). The apps do not use these scripts: the Android Gradle
> build compiles the core itself ([FFI bindings → Android](ffi-bindings.md#android)), and the
> iOS app links the XCFramework from `tools/scripts/build-apple-core.sh`
> ([FFI bindings → Apple](ffi-bindings.md#apple)).
>
> Everything below is read from the script sources. The scripts were **not
> run** for this page: they need Xcode or the Android NDK, and they write files
> into the repository.

## Environment

| Item | Value | Source |
|------|-------|--------|
| Rust toolchain | `1.99.0` (pinned), components `rustfmt`, `clippy` | `rust-toolchain.toml` |
| MSRV | `1.99` | `rust-version` in root `Cargo.toml` |
| Swift | language mode 6, strict concurrency (`SWIFT_VERSION`) | `clients/ios/project.yml` |
| iOS / macOS minimum | iOS 15, macOS 12 | same |
| Android app | `minSdk 26`, `compileSdk 37.1`, `targetSdk 37` | `clients/android/app/build.gradle` |
| Android NDK | any; `ANDROID_NDK_HOME` must be set | `build-android.sh` |

Run every script from any directory: each resolves the repository root from
its own path and builds there.

## Cargo package metadata

Workspace helper crates, including unpublished test support, inherit `license.workspace = true`.
`cargo deny` checks license metadata even for crates with `publish = false`.

The dev image downloads both Detekt JARs from the Google Cloud Maven Central mirror and
checks their pinned SHA-256 digests before use.

## Cargo lockfiles

- A sudden Apple IPA/ZIP size jump: grep the release-sizes `build.log` artifact for embedded
  `libswift_*.dylib`. Swift 6 mode with a deployment target below iOS 15 / macOS 12 embeds the
  back-deployed concurrency runtime. Download artifacts with `gh run download <id> -n <name>`.
- `clients/linux`, `clients/windows`, `clients/macos` and `tests/fuzz` have their own `Cargo.lock`,
  built `--locked` in CI. A new dependency of a shared crate (`rust/client`, `rust/profile`, ...) or of
  `clients/desktop` code must be added to each of them; when two versions of a crate are locked,
  the dependency line names the version (`"miniz_oxide 0.8.9"`). Tests in `clients/desktop`
  compile into all three desktop apps, so their dev-dependencies go into each `Cargo.toml` file.
  A new dependency needs an `ADR:` trailer ([triggers](../decisions/README.md#triggers)); the
  pre-commit hook does not check it, so run `make quality` before such a commit.
  Before merging a grouped Dependabot PR, check release dates despite the configured cooldown
  and regenerate every affected platform lockfile; bot PRs can omit a separate lockfile.

A shared path crate’s dependency change can affect the root, native desktop and fuzz
workspaces. Resolve the affected lockfiles and preserve unrelated dependency edges and
versions. Validate each affected manifest with `cargo metadata --locked --offline` or
`cargo tree --locked --offline --depth 0`. Metadata with `--no-deps` skips resolution.

The root, Linux, macOS, Windows and fuzz manifests patch `libp2p-connection-limits` 0.7.0 to
`vendor/libp2p-connection-limits-0.7.0`. This backports upstream PR 6709 because no fixed
crates.io release exists. The vendored manifest records the archive SHA-256 and exact upstream
fix commit. Its focused final-close regression runs in quality; the upstream network/quickcheck
harness and its unused test dependencies are not vendored into the test target. Remove the path entries and
vendored crate after a compatible published release contains that fix; do not replace the
minimal backport with a later upstream checkout containing unrelated changes. Android's staged
source copy and the Linux desktop packaging copy include `vendor/` so the patch resolves during
JNI and offline release builds.

## Local build and packaging

Run targeted `rustfmt` with the edition in the crate's Cargo manifest. A different edition
can reorder imports differently from `cargo fmt`.

Local build artifacts, reports and generated bindings go under `build/`.
`.cargo/config.toml` sets the default Cargo target directory. Set `CARGO_TARGET_DIR`
when a build needs an isolated target directory.

The Linux, Windows and macOS Tauri crates are separate from the root workspace and share
`clients/desktop/ui`. For iOS, add new `DYApp/*.swift` files to the app target's explicit
source list in `clients/ios/project.yml`.

macOS uses the shared Tauri desktop client. On macOS/Xcode,
`python3 tools/scripts/build-macos-client.py --profile release --universal`
builds both Darwin targets, verifies the merged architectures, and assembles
`build/macos/release/DYApp.app` with localized camera descriptions and ICNS icon.
The output must be fresh; the script never replaces an existing app. It requires
no XcodeGen or UniFFI bindings. Native CI uses a debug bundle with `ui-smoke`;
release workflows reject smoke markers before packaging the unsigned ZIP.

`make build` runs `tools/scripts/build-rust.sh` in the shared development image.
`make deb` runs `tools/scripts/build-deb.sh` in the Debian 12 packaging image,
then runs package-install tests from `tests/scripts/`. The clean Debian
client package test starts a real D-Bus Secret Service in separate Xvfb sessions
and user homes for the DEB and tarball binaries, with each user's check log in
its own writable report directory. These production binaries omit the `ui-smoke` Cargo feature;
the package checks reject injected test hooks, verify rendered setup through native accessibility,
and close the app cleanly. Feature-enabled native CI separately exercises both system and file
identity storage. On a
version tag, the release workflow checks that the Linux client version matches
the tag. It collects `dyapp_X.Y.Z_amd64.deb`, includes it in `SHA256SUMS`,
attests its provenance and publishes it with the server package. A Windows
2022 job builds and smoke-tests the portable ZIP. Tagged releases include it
in the checksums, provenance attestation and GitHub Release. Manual
workflow runs only build artifacts. The release includes the four `dyapp-readme-*.webp`
files and `dyapp-readme-manifest.json` in the exact inventory, checksums and provenance.
Run the [native README capture](../testing/ui-testing.md#regenerate-the-readme-illustrations)
on the exact candidate before tagging. With `readme_bundle=true`, a manual rehearsal
also checks the selected bundle and uploads its checksum list as Actions evidence.
Release preflight requires that artifact from the exact selected rehearsal.
`tools/docker/Dockerfile.linux-base` holds the shared Linux client build
requirements. `tests/docker/Dockerfile.linux-test` adds Xvfb and test binaries;
the packaging image uses the shared base without test-only packages.
`make prepare` builds the base before the Linux test and packaging images. The release
workflow uses `make deb-build-prepare` followed by `make deb-build image-build` to produce Linux
artifacts. The separate Linux package acceptance workflow prepares the test images with
`make deb-prepare`, runs `make deb image`, and launches the Linux tarball on Ubuntu.
The tarball and image node tests wait for a successful Info response before checking status.
The tarball check runs implicit `dyappd status` outside the unpacked archive directory so
the bundled example configuration cannot mask the installed system configuration.

### Why

Package installation and startup tests provide feedback before tagging. Running them only
for relevant PRs, on a schedule or on demand avoids building packages on every CI invocation.
The tagged Linux release keeps artifact validation and provenance checks.

## Client update feed generator

`python3 tools/scripts/release-candidates.py RELEASE.json TAG COMMIT` extracts
untrusted package candidates from a GitHub REST release response. `COMMIT` must
be resolved independently from the tag; the adapter does not verify package
bytes or provenance. Its output is deliberately incompatible with the trusted
inventory accepted by the generator below.

`python3 tools/scripts/verify-release-packages.py TAG` runs from the checked-out
tag with GitHub CLI authentication. It fetches release metadata and exact
client packages, verifies downloaded bytes against GitHub's digest and requires
a build attestation pinned to the repository, release workflow, tag and commit.
Only its output can become the trusted inventory below. Android verification
also requires the validated preceding feed supplied by `stage-update-feed.py`,
the independent `ANDROID_RELEASE_CERT_SHA256` pin and managed SDK tools. It
checks application/version/signature and compares the preceding attested APK.
The verifier accepts the SDK's numbered signer or v3.0 signer label and requires exactly one
certificate digest matching the pin. Direct invocation without prior context refuses Android inventory.
The tagged release workflow checks installation and startup of its signed APK,
then stages the feed after publishing the assets. The verifier uses the attested
Apple archives as evidence for `build-from-source` entries. The workflow uploads
`stable-update-feed` and the Pages artifact. Running the verifier locally
requires a published tag and matching checkout.

### Release candidate and tag checks

Follow the [release tag policy](../operations/deployment.md#release-tag-policy). To collect
optional CI and rehearsal evidence before tagging, check out the candidate commit with no staged
or unstaged changes to tracked files and run
`python3 tools/scripts/release-checklist.py candidate v0.0.1` with GitHub CLI authentication.
It checks the required CI results and a successful manual `release.yml` run on that commit,
and writes `build/release-candidate.json` and `.md`. Review `clients/mobile-os-baseline.json` on
every candidate; its `reviewed_release` must match that version, with any baseline change explicitly
approved. The rehearsal checks that its checksum
manifests cover every Linux package and Windows ZIP it attests. Use the reported rehearsal's
retained unsigned Apple packages and SPDX checksum and provenance evidence to close the
corresponding pre-release blockers. Each Apple artifact contains only the named iOS IPA or
macOS ZIP. For pre-tag verification, use `SHA256SUMS` from `apple-rehearsal-checksums` in the
same run. The rehearsal attests both archives and the checksum manifest. When verifying them
with `gh attestation verify`, use the rehearsal's source ref (for main, `refs/heads/main`)
and exact commit with `--source-ref` and `--source-digest`. The macOS rehearsal launches the
extracted Release bundle on its fresh runner account after `lipo <executable> -verify_arch arm64 x86_64`
verifies both slices. It records the ZIP digest, visible
`Create ID` button, and clean exit in `release-evidence-macos`. The native accessibility probe
checks the packaged app without enabling UI smoke hooks. The tagged workflow verifies the files
and image it will publish.
The candidate report also links the retained `android-release-unsigned` APK for rehearsing
the Android manual's checksum procedure. The tag workflow signs and verifies the release APK.

`python3 tools/scripts/release-checklist.py preflight TAG` is the tagged release admission gate.
It checks the exact tag and the strict version/changelog contract using the checked-out
repository. It writes escape hatches and accepted risks to `build/release-preflight.json`
and `.md` for the protected `release` environment. `release-checklist.py attest TAG
build/release ghcr.io/abbat/dyappd@sha256:DIGEST` verifies every local Release file and the image
against the tag, commit, repository and release workflow before the Release is created. The
update-feed verifier below reuses that attestation boundary for downloaded client packages.

### Offline feed generation

`python3 tools/scripts/build-update-feed.py INVENTORY.json [PREVIOUS.json]`
prints a deterministic schema 1 stable feed. The inventory is trusted release-CI
input, and the optional previous feed must already come from the fixed trusted
origin. The script checks structure, asset names and digests, supported methods,
version order and rollback; it does not fetch releases, verify attestations or
publish Pages. See [client updates](../design/client-updates.md#offline-feed-generator-checkpoint)
for the inventory contract and current platform limits. Release CI gates this
output before Pages; source wiring is implemented, live acceptance remains open.

## What each script does

### `build-all.sh`

`--ios`, `--android`, `--web`; no flag means all three. It calls the two
scripts below. For `--web` it runs
`cargo build --target wasm32-unknown-unknown --release` on the **whole
workspace**. No crate has `wasm-bindgen` exports, so even if that build
succeeded (not verified), the result would be rlibs, not a JavaScript-loadable
module. There is no web frontend in the repository.

### `build-ios.sh`

| Step | What happens |
|------|--------------|
| Prerequisites | Exits if `rustup` or `xcodebuild` is missing |
| Targets | **Installs** `aarch64-apple-ios`, `aarch64-apple-ios-sim`, `x86_64-apple-ios` with `rustup target add` if missing |
| Build | `cargo build -p <crate> --target <t> --release --lib` for `dyapp-identity`, `-profile`, `-p2p-net`, `-messaging`, `-video` |
| Headers | Copies `build/uniffi-headers/*` if that directory exists. Nothing creates it |
| Modulemap | Writes `build/ios-build/frameworks/Modules/module.modulemap` for `DYAppCore`, with umbrella header `DYAppCore.h`, which does not exist |
| XCFramework | **Placeholder**: prints "requires manual Xcode setup" followed by "✓ XCFramework created". Nothing is created |

These four crates have no `crate-type`, so they build only as **rlib**, which
Xcode cannot link. `dyapp-ffi`, the only crate with an exported surface,
is not built. The final "✅ iOS build complete!" is printed regardless.

### `build-android.sh`

| Step | What happens |
|------|--------------|
| Prerequisites | Exits if `rustup` is missing or `ANDROID_NDK_HOME` is unset; **runs `cargo install cargo-ndk`** if it is missing |
| Targets | **Installs** `aarch64-linux-android`, `armv7-linux-androideabi` if missing |
| Build | `cargo ndk -t <triple> -o build/android-build/lib -- build -p <same four crates> --release --lib` |
| Organize | Copies `*.so` from `build/android-build/lib/<triple>/` to `build/android-build/gradle/jniLibs/<abi>/` |
| Writes into the repo | `clients/android/build-rust.gradle` and `clients/android/CMakeLists.txt`. Neither is tracked, and `clients/android/app` does not apply either |
| Verify | Exits 1 with "No libraries found" when `jniLibs` has no `.so` |

The four crates are rlib-only, so there are no `.so` files to copy, and
`verify_build` is expected to fail. The generated CMake file imports
`libdyapp_core.so`, which no crate produces, and no JNI symbols such as
`nativeInitialize` exist on the Rust side.

### `build-uniffi.sh`

Fails to generate bindings and still reports success. See
[FFI bindings](ffi-bindings.md#toolsbuild-scriptsbuild-uniffish).

## Gradle dependency verification

`clients/android/gradle/verification-metadata.xml` lists the SHA-256 of every Gradle artifact and
metadata file the Android build resolves: plugins, libraries, lint and test dependencies. Gradle
refuses an artifact that is missing from the file or whose checksum differs, so a tampered or
unexpected artifact fails the Android build. Signatures are not checked.
The Compose 2.4.21 plugin marker POM has two reviewed byte representations, from Maven Central
and the Gradle Plugin Portal. Both declare only the same pinned compiler-plugin dependency;
Central includes additional descriptive publication metadata. Both exact SHA-256 values are
listed for that POM only. This does not relax compiler JAR or other dependency checks.
The Compose BOM can advance independently of the Kotlin compiler. Keep the compiler plugin and
the AGP Kotlin substitution on the same version supported by the hosted CodeQL Kotlin extractor.
The root `settings.gradle` substitutes fixed versions for vulnerable AGP build-classpath and
project configurations, including the separate release lint tool, before Gradle reads their
metadata. The requested vulnerable versions are split across string literals so Dependabot
cannot mistake them for dependency declarations and rewrite the match side. Its substitutions
and this checksum inventory must change together. The 2026-10-23 update replaced commons-lang3,
jose4j, Bouncy Castle and jdom2, and removed old httpclient and Kotlin plugin entries; the
2026-11-11 update replaced Guava (GHSA-xxph-c9ww-hj94). Check
`buildEnvironment`, Android tests and Scorecard after any substitution change; these packages are
not in the app runtime.

Dependabot does not update the verification file, so a Gradle replacement-target update PR fails
the Android build until the file is regenerated on its branch. Run the manual
`gradle-verification` GitHub Actions workflow on `main` with `source_ref` set to the full,
lowercase SHA of the reviewed PR head from this repository:

```bash
gh workflow run gradle-verification.yml -f source_ref=<reviewed-head-sha>
```

It uses the existing pinned Android Docker toolchain and an empty Gradle cache, resolves every
resolvable project configuration, excluding project outputs (which have no Maven checksum),
and the detached Linux AAPT2 artifact using the installed AGP version and packaged build number.
It does not compile or package the app, and uploads
`gradle-verification`: candidate XML, before/after diff, exact source SHA, checksum and resolution
log. It neither commits the candidate nor merges the PR. Review new coordinates and publisher
artifacts before committing the XML to the dependency branch, then require ordinary CI; successful
generation alone does not prove compatibility. Dispatch records the operator's choice of reviewed
source. The tooling job builds from the dispatched main commit and imports the existing Android
toolchain cache. The separate generation job verifies and loads the image by SHA-256, verifies
the fetched commit, then archives the reviewed tree into a disposable Gradle working directory.
Gradle runs without checkout credentials, a Docker socket or access to the tooling job's cache. Configuration resolution does not cover
artifacts downloaded only inside task actions; ordinary CI may identify additional entries.

For local regeneration, the old requested versions must
stay fixed in substitution rules; changing them to the replacement versions reintroduces the
vulnerable artifacts. Delete the file, run the image build's tasks online in the current image
with an empty Gradle cache (a cached artifact skips the BOMs and parent POMs that a fresh download
reads) and the branch's `clients/android` mounted, then review the changed entries in the diff:

```bash
rm clients/android/gradle/verification-metadata.xml
docker run --rm --user 1000:1000 -e GRADLE_USER_HOME=/tmp/gradle \
  -v "$PWD/clients/android:/app/clients/android" \
  dyapp:android-test bash -c 'cd clients/android && ./gradlew --no-daemon \
  --write-verification-metadata sha256 :app:assembleDebug :app:assembleDebugAndroidTest \
  :app:compileDebugUnitTestKotlin :app:testDebugUnitTest :app:assembleRelease :app:bundleRelease \
  -x cargoNdkRelease -x cargoNdkDebug -x cargoHostRelease -x cargoHostDebug \
  -x uniffiBindgenRelease -x uniffiBindgenDebug'
```

## Unsigned Android Release

`build-android-release.sh` also wraps argument/startup failures with mapped
results. A missing report directory argument prints the usage line and exits
with status 1 before SDK setup, regardless of the shell locale. `--raw` bypasses
the frontend and `--help` prints usage with status 0. The captured Gradle build
log remains in the report directory. `--ci` routes the full failure output of the
[APK hardening check](../manuals/android.md#release-hardening) through container
stdout for [host capture](check-output.md), while ordinary output goes to stderr.
Release builds require `SOURCE_DATE_EPOCH` from the source commit, disable Rust
wrappers/incremental output and remap Rust/C/C++ source paths through the shared
`android_release_environment.py` helper. Its C/C++ flags enable
`-fstack-protector-strong` and `_FORTIFY_SOURCE=2` for bundled native dependencies;
the build system retains control of optimization levels. The nightly reproducibility job uses
this same runner and compares complete unsigned packages without normalization.

The Gradle release dependency inventory lists each resolved module once and sorts
entries by group, module name and version before generating the SPDX SBOM.
The release workflow rejects an empty inventory, missing or non-string coordinates, and duplicate
coordinates before generating or attesting the Android SPDX file.

The `dyapp:android-test` image carries the source and a writable Gradle cache, so
the runner works in a throwaway container without network:

```bash
mkdir -p build/android-release && chmod 777 build/android-release
docker run --rm --network none --user 1000:1000 \
  -e SOURCE_DATE_EPOCH="$(git show -s --format=%ct HEAD)" \
  -v "$PWD/build/android-release:/reports" \
  dyapp:android-test bash /app/tools/scripts/build-android-release.sh /reports
```

Compose service `android-release` (profile `release`) builds this image, the full
`Dockerfile.android-test`; the test services use only its `android-tools` stage
(see [UI testing](../testing/ui-testing.md#android)). The image build caches the
Release Gradle dependencies, Release lint included, by running the Release tasks
without the release Rust core and discarding their packages. The runner uses
offline mode and installs nothing. It requests
`assembleRelease` and `bundleRelease`, including release Rust JNI libraries; it
does not set `dyapp.prebuiltRust` and does not skip `lintVitalAnalyzeRelease`.

`build.log` retains Gradle output. On success `packages.json` records APK/AAB
bytes, SHA-256 and the required arm64-v8a/x86_64 entries. The verifier requires
nonempty manifest/dex/library members, rejects duplicate ZIP names and native ABIs
outside arm64-v8a/x86_64, and checks 64-bit little-endian ELF machine identifiers
for every native library, including dependency AAR payloads. This is
structural verification, not a signature or installation test. Before exporting the unsigned APK,
the runner additionally checks every packaged JNI library with the unchanged Android ELF hardening
profile and runs the installed SDK's `zipalign -c -P 16 4`. A missing/non-executable alignment tool
or either failed check stops both package exports. These checks reuse the already-built APK; they
perform no signing or additional compilation. The final signed APK is checked again independently.
The runner expects `app-release-unsigned.apk` and `app-release.aab` and copies
both verified packages into the report directory. `release-sizes.yml` runs it on
schedule and gates both unsigned packages ([size policy](ci-base.md#artifact-size-budgets)).
The manual `release.yml` rehearsal signs its exact unsigned Release APK with an ephemeral
runner key and verifies that the complete APK payload matches before installing it on a fresh
API 31 emulator. The first-run lock setup renders after a real UniFFI call. The
`android-release-rehearsal-startup` receipt records the input and installed APK digests,
source, run, version and emulator SDK. Tagged release preflight requires that receipt from the
same successful rehearsal.
The tagged `release.yml` workflow builds the same unsigned APK, signs it in a
separate job using the protected `android-release` environment, verifies the
signature and compiled adaptive launcher resources, and publishes the signed APK
with checksums and provenance. The install runner regression omits each required launcher
resource in turn and verifies that the check stops before invoking ADB. The workflow
fails closed until the maintainer provisions the signing key and secrets. See the
[Android release manual](../manuals/android.md). Store distribution is not planned
for v0.0.1.

### Why UniFFI binding generation runs on the host

Gradle generates separate Kotlin bindings for Debug and Release. Each variant builds the
host FFI library with the same Cargo profile as its Android JNI library. This keeps debug-only
fixture methods out of the Release bindings.
The Android JNI library uses UniFFI's default features. Cargo enables UniFFI's `cli`
feature only for non-Android targets. Android all-target checks can still compile the binary
entry point, which exits with an explanation if invoked there. Build-time scaffolding uses
the separate `uniffi/build` host dependency.

Keeping the generator out of Android's normal dependency graph removes the bindgen object
that contributed the first differing exception-table bytes in paired release builds.
A clean Cargo dependency tree verifies this boundary. The nightly byte comparison verifies
reproducibility of the complete packages and both JNI libraries.

## iOS sticker import fixtures

The conversations UI test stages its TAR fixtures in the app's `Documents` directory and
selects them through the system document picker. The iOS app preprocesses its `Info.plist`
to emit the two Boolean Files-sharing keys in Debug builds only. The release packager
rejects an iOS bundle if either key is present in its built `Info.plist`. The native fixture
build checks that both keys are Boolean true in the simulator app before uploading it to shards.

### Why

Files uses both `UIFileSharingEnabled` and `LSSupportsOpeningDocumentsInPlace` to show the
app's folder. Declaring the keys in the plist ensures they reach the bundle even when Xcode
ignores a user-defined `INFOPLIST_KEY_*` setting.

## Unsigned Apple Release packages

`build-apple-core.sh` uses the shared concise check frontend; its `--raw` first
argument preserves direct build diagnostics and the remaining scope/profile
arguments. Native release CI archives its raw frontend log alongside package
measurements and Xcode logs.

`tools/scripts/package-apple-release.py <ios|macos> <DYApp.app> <new-archive>`
verifies bundle structure and packages an app in approved native Apple CI. Its CLI
uses `xcrun lipo` and requires `GITHUB_ACTIONS=true`; pure packaging tests run in
Docker with fixture architecture lists. iOS requires platform `iphoneos` and
arm64; macOS requires `macosx` with both arm64 and x86_64. The executable must be
a nonempty file with owner execute permission, named by a basename in the
platform's generated `Info.plist`.

IPA members live under `Payload/DYApp.app/`; macOS ZIP members under `DYApp.app/`.
Member order and timestamps are normalized; executable modes and internal
symlinks are preserved. Links outside the app, archive paths inside it and
existing archive outputs are rejected. Package structure checks cover platform,
architecture and filesystem layout.

`release-sizes.yml` requests native macOS-15 Release builds for device iOS arm64
and universal macOS arm64/x86_64. iOS uses `build-apple-core.sh ios-device release`,
XcodeGen and `CODE_SIGNING_ALLOWED=NO`. UniFFI generates Swift bindings from a host
library built with the same Cargo profile and feature flags as the iOS library.
This keeps Debug-only exports out of Release bindings. macOS uses
`build-macos-client.py --profile release --universal` over the shared Tauri crate.
The macOS release executable uses Apple's `-reproducible` linker mode before ad-hoc
signing. The reproducibility workflow compares the complete packaged ZIP bytes. On native
platforms it downloads each build into its own replica directory so the comparison report can
identify the missing replica when only one build uploads a package.
`tools/scripts/apple-release-in-ci.py <ios|macos>` packages the app, checks the
macOS executable with `check-hardening.py` and the ZIP icon with
`tests/scripts/check-macos-icon.py`, and records
bytes/hash/source/compiler in `measurement.json`, together with Xcode version
and captured logs. The existing universal ZIP budget predates Tauri; refresh it
only from a native CI measurement with the correct compiler and profile.

For a focused universal macOS packaging check, run
`gh workflow run release-sizes.yml --ref main -f macos_only=true`.
This keeps the unsigned app and size evidence as workflow artifacts. The optional
input selects only macOS; scheduled runs and the default manual run build all platforms.
The producer checks the real package bytes and writes `size.json`/`size.log`
using the exact `HEAD^..HEAD` source range. Keep toolchain/profile measurements
separate when changing the producer ([size policy](ci-base.md#artifact-size-budgets)).
The unsigned IPA and ad-hoc signed ZIP are kept as the run's `apple-ios-unsigned` and
`apple-macos-unsigned` artifacts. The macOS producer verifies the extracted bundle
with `codesign --verify --deep --strict` and rejects a modified copy. A tag's `release.yml` runs the same producer with no
build cache and publishes the files under versioned names. The project has no Apple account, so upstream
Developer ID signing and notarization are not done: the [macOS](../manuals/macos.md) and
[iOS](../manuals/ios.md) manuals show how an account holder builds and signs a copy.

## What a working build would need (roadmap)

Not implemented. This is the order in which the gaps block each other:

1. Build `dyapp-ffi` instead of the four internal crates.
2. **iOS and macOS:** done in `tools/scripts/build-apple-core.sh` (Swift bindings and an
   XCFramework, see [FFI bindings → Apple](ffi-bindings.md#apple)); explicit Release
   core/package production is measured and size-gated in native CI.
   Signing, notarization and App Store distribution remain planned.
3. **Android:** done in `clients/android/app/build.gradle` (`cargo ndk` for arm64-v8a and
   x86_64, Kotlin bindings, JNA). The [offline Release runner](#unsigned-android-release)
   packages unsigned APK/AAB, measured and size-gated in scheduled CI. The tag
   workflow signs and publishes the APK once its protected secrets are provisioned;
   store distribution is not planned for v0.0.1.
4. **Web:** needs its own `wasm-bindgen` crate and a decision on which core
   crates can target `wasm32` (sockets and `sled` storage cannot). There is no
   such crate today.
5. CI: there is no build-matrix workflow. `.github/workflows/` has no
   cross-compile job.

## Troubleshooting

| Symptom | Cause |
|---------|-------|
| iOS script says "XCFramework created", but there is nothing in `frameworks/` except `Modules/` | Expected: the step is a placeholder |
| Android script ends with "No libraries found in build output" | Expected: the built crates are rlib-only |
| `ANDROID_NDK_HOME not set` | `export ANDROID_NDK_HOME=<sdk>/ndk/<version>` |
