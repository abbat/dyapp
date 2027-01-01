# FFI Bindings (UniFFI)

How Swift/Kotlin bindings are produced from the Rust core. The API itself —
exports, errors, ownership, threading, security — is defined only in
[FFI Contract](../architecture/ffi-design.md); this page does not repeat it.

> **Status:** the Android app generates Kotlin bindings and builds the core for
> each ABI during its Gradle build; `tools/scripts/build-apple-core.sh` generates Swift
> bindings and an XCFramework for iOS and macOS. Generated files are build outputs
> and are never committed.

## Inputs

| Item | Value |
|------|-------|
| Crate | `rust/ffi` (package `dyapp-ffi`, lib `dyapp_ffi`, `crate-type = ["cdylib", "rlib"]`) |
| UniFFI | `0.32.2` (`Cargo.lock`), features `cli` (runtime) and `build` (build-dependency) |
| Interface | proc macros in `rust/ffi/src/lib.rs`; `rust/ffi/src/dyapp.udl` holds only `namespace dyapp {};` |
| Scaffolding | `rust/ffi/build.rs` runs `uniffi::generate_scaffolding("src/dyapp.udl")` |
| Generator | `rust/ffi/src/bin/uniffi-bindgen.rs`, a bin target calling `uniffi::uniffi_bindgen_main()`, so the generator always matches the crate's UniFFI |

## Generating bindings

The generator runs in library mode: it reads the interface from a host build of
`libdyapp_ffi.so`. Build the whole package first: `cargo run` of the bin alone
does not produce the cdylib.

```bash
cargo build --locked -p dyapp-ffi
build/debug/uniffi-bindgen generate \
    --library build/debug/libdyapp_ffi.so --language kotlin --no-format --out-dir <dir>
```

Kotlin output is one file, `uniffi/dyapp/dyapp.kt` (package `uniffi.dyapp`). It
loads `libdyapp_ffi.so` through JNA (`net.java.dev.jna:jna`, the `@aar` artifact
on Android) and throws `CoreException` for a failed call.

On Android, `DYApplication.onCreate` also loads the same library through `System.loadLibrary`
and calls the JNI export `Java_com_dyapp_DYApplication_nativeInit` (`rust/ffi/src/android.rs`). It stores the Java VM and
the application `Context` in `ndk-context` once per process, so the libp2p DNS resolver can read
the system name servers.

### Why DNS uses the Android application context

The Kotlin application loads Rust through JNA. `DYApplication.nativeInit`
registers the Java VM and a global application context before activities and
services start, so the resolver can query `ConnectivityManager` through JNI.
`ACCESS_NETWORK_STATE` permits that lookup. A fixed public resolver would
bypass the user's DNS or VPN. Passing settings through each Kotlin call could
retain stale servers, and removing DNS would break hostname seeds.

When system DNS configuration is unavailable, the swarm logs a warning and
can still dial IP addresses. Hostnames require a new swarm once DNS is available.
Mobile checks and publication create new swarms, while a long-running node
needs a restart.

Debug builds with `android-ui-fixtures` expose `androidContextReady` and
`androidDnsProbe` for the native instrumentation suite. The probe uses a controlled resolver for a
real hostname lookup and the same empty-config fallback as production before a literal TCP
connection. Release builds exclude both exports.

## Android

`clients/android/app/build.gradle` wires both steps into the app build; outputs land in
`build/android/app/rust`:

| Task | Runs | Output |
|------|------|--------|
| `cargoHostDebug` / `cargoHostRelease` | Build the host FFI library and generator with the matching Cargo profile | Host library and generator under `build/debug` or `build/release` |
| `uniffiBindgenDebug` / `uniffiBindgenRelease` | Generate Kotlin from the matching host library | `build/android/app/rust/<buildType>/kotlin`, added to that variant's Kotlin sources |
| `cargoNdkDebug` / `cargoNdkRelease` | `cargo ndk --platform 31 -t arm64-v8a -t x86_64 -o … build --locked -p dyapp-ffi --lib` (`--release` for release; debug builds drop debuginfo) | `build/rust/<buildType>/jniLibs/<abi>/libdyapp_ffi.so` |

Both run before `preDebugBuild`/`preReleaseBuild`. They need Rust 1.99.0 with the
`aarch64-linux-android` and `x86_64-linux-android` targets, `cargo-ndk` 4.1.2,
the NDK (`ANDROID_NDK_HOME`, r29 `29.0.14206865`) and a host C toolchain;
`tests/docker/Dockerfile.android-test` installs all of them. The property
`-Pdyapp.prebuiltRust` skips both tasks and reuses `build/rust` from an earlier
build; the Docker unit-test run uses it because it has no Rust sources.
`-Pdyapp.debugAbis=x86_64` (a comma-separated ABI list) limits both `cargoNdkDebug`
and debug native-library packaging; the Docker test build passes it because its debug
packages run only on the x86_64 emulator. Each build type applies the same ABI list to
cargo-ndk and Gradle `ndk.abiFilters`, so dependency AARs cannot add architectures without
the corresponding core. Release always builds and packages only arm64-v8a and x86_64.

`python3 tools/scripts/jna_aar.py` takes `--source ORIGINAL.aar`,
`--native-dir JNI_DIRECTORY`, `--output HARDENED.aar` and `--report REPORT.json`.
It prepares a deterministic JNA AAR from
protected `arm64-v8a/libjnidispatch.so` and `x86_64/libjnidispatch.so`. It checks both
libraries with the shared Android ELF policy, preserves every non-JNI member byte,
and records the original AAR, Java archive, output and native-library hashes.
Invalid native/AAR inputs are rejected before output creation; existing outputs are
never overwritten.

The Android tooling Dockerfile prepares this artifact in `jna-native-builder` from
`tools/jna-native.json`; the final `android-tools` stage receives only the AAR and
`manifest.json` under `/opt/dyapp/jna-native`. Autotools and source archives stay in
the builder stage. Downloads use fixed origins, SHA-256 pins and a 256 MiB limit. The source
archive falls back from GitHub codeload to the independent `gh-proxy.com` mirror, and the AAR
falls back from Maven Central to its Google Cloud mirror; every response must still match the
same pinned checksum.
`jna_source.py fetch --inputs INPUTS` downloads the inputs; `jna_source.py prepare
--inputs INPUTS --work WORK` verifies them, extracts only regular source files and
generates vendored libffi configure files. `jna_native.py --work WORK --ndk NDK
--output OUTPUT` verifies the prepared tree, generates headers with JDK 17, compiles
both API 31 slices and checks their JNI exports against the original AAR. Work and
NDK paths must contain no spaces or make metacharacters. The pinned native API
version is checked against the original Java bytecode rather than the upstream
Makefile default. The output manifest records source, Java, native and AAR hashes.
The app applies `clients/android/harden-jna.gradle`: a cacheable AAR transform keeps
`net.java.dev.jna:jna` as the Maven component and verifies the schema, Maven version,
original/prepared AAR hashes, all non-JNI resources and both JNI hashes before copying
prepared bytes. Other AARs pass through. Missing or mismatched prepared input fails
the build without a fallback to the original JNI library. Local verification can set
`-Pdyapp.jnaNativeDir=/absolute/prepared/directory`; normal builds use the image path.
The Kotlin CodeQL job exports only this verified bundle through the Dockerfile's
`jna-native-export` target into `build/codeql-jna-native` before starting CodeQL tracing.
Its host Gradle build receives that absolute directory explicitly and applies the same
provenance checks. It reads Android's layer cache without loading the SDK image or
replacing hardened JNI with the upstream AAR. Local fixture checks prove step wiring;
actual export and Kotlin extraction still require the CodeQL CI job.
The Android unit suite runs `tests/scripts/check-jna-transform.py` against pinned
Gradle and cached real JNA artifacts: positive resolution, invalid provenance/payloads
and cache invalidation after a changed prepared artifact. Reports retain the two
Gradle logs; successful checks print one summary line.

Before either Android instrumentation lane installs its existing APKs,
`tests/scripts/android_runtime_inventory.py` hashes the base, upgrade and test
packages and every native payload. Application APKs must contain x86_64 JNA and
the FFI library; packaged JNA hashes must match the actual image's verified
prepared AAR manifest. The fresh per-container `android-artifacts.json` includes
that full producer manifest and its checksum; an older receipt is never overwritten.
CI retains the source HEAD, tools-image ID and actual container image IDs separately,
joined to receipts by hostname. These inventories support runtime provenance;
signed-release hardening remains its own gate.

## Apple

`tools/scripts/build-apple-core.sh [ios|ios-device|ios-simulator-arm64|all] [debug|release]` runs
on macOS with Xcode. The defaults remain `all debug`; `ios-device` builds only
the device slice. Swift CodeQL uses `ios-simulator-arm64` to build the full app
for one simulator architecture. The host library used for binding generation and the target
static libraries use the selected profile and the same feature flags. This keeps
conditional exports consistent across Swift bindings and native slices. Outputs
land in `build/apple`:

| Step | Runs | Output |
|------|------|--------|
| Bindings | `cargo build <profile flags> --locked -p dyapp-ffi --target <host>`, then `uniffi-bindgen generate --library …/libdyapp_ffi.dylib --language swift` | `swift/dyapp.swift`; `headers/dyappFFI.h` and `headers/module.modulemap` (module `dyappFFI`) |
| Static libraries | `cargo rustc <profile flags> --locked -p dyapp-ffi --lib --crate-type staticlib --target <t>` per target, so `crate-type` stays `cdylib`/`rlib` for the other builds | `build/<t>/<debug-or-release>/libdyapp_ffi.a` |
| Slices | `lipo` merges the architectures of one platform: `ios` = `aarch64-apple-ios`; `ios-simulator` = `aarch64-apple-ios-sim` + `x86_64-apple-ios` | `<slice>/libdyapp_ffi.a` |
| XCFramework | `xcodebuild -create-xcframework` with one `-library`/`-headers` pair per slice | `DyappFFI.xcframework` |

The default libraries are unoptimised dev builds without debuginfo; `release`
uses the workspace release profile. Both target iOS 15 and macOS 12 (`IPHONEOS_DEPLOYMENT_TARGET`, `MACOSX_DEPLOYMENT_TARGET`), the apps'
deployment targets. `clients/ios/project.yml` compiles
`build/apple/swift/dyapp.swift` into the app and link the XCFramework without
embedding it, so run the script before XcodeGen. There is no Xcode build phase:
Xcode resolves an XCFramework before any script phase could build it.

## Linux, Windows, macOS

The Tauri apps call the core crates directly and need no bindings. UniFFI does
not produce a public C API; the native symbols are UniFFI-internal (see the
contract).

## `tools/build-scripts/build-uniffi.sh`

**Do not treat a successful run as proof of bindings.** The script:

- calls `cargo run --bin uniffi-bindgen generate src/ffi.rs` (wrong input),
  catches the failure, prints a warning and continues;
- overwrites `tools/xcode-uniffi-build.sh`, `clients/android/build-uniffi.gradle` and a
  root `UNIFFI_SETUP.md` with templates that build the nonexistent package
  `dyapp-core` and describe a nonexistent `src/ffi.rs` API with UniFFI 0.25;
- prints `✓ Verification OK` and `✅ UniFFI binding setup complete!` without
  checking for any output (read from the source; the script was not run, since
  it writes into the repository).

It should exit nonzero when bindings are missing and never write sources. The
Android build does not use it.

## What is not implemented

- Signed/notarized Apple release distribution; the release producer measures unsigned CI packages.
- A drift check of the generated interface; the UI tests only call it.
- FFI tests beyond the `dyapp-ffi` unit tests and the Android, iOS and macOS UI tests, which
  check the peer ID the apps show.
