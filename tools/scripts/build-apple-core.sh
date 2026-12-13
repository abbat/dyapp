#!/bin/bash
# Builds rust/ffi into build/apple/DyappFFI.xcframework and generates its Swift bindings into
# build/apple/swift; both are build outputs. Needs macOS with Xcode and the Rust targets below.
# ios includes simulators; ios-device omits them. ios-simulator-arm64 builds one simulator slice.
set -euo pipefail
cd "$(dirname "$0")/../.."
if [[ ${1:-} != --raw ]]; then
    exec python3 tools/scripts/run-check.py \
        --log-dir "${DYAPP_CHECK_LOG_DIR:-build/check-output}" \
        apple-core -- bash "$PWD/tools/scripts/build-apple-core.sh" --raw "$@"
fi
shift
out=build/apple
# An unoptimised core with debuginfo is hundreds of MB per target.
export CARGO_PROFILE_DEV_DEBUG=0 IPHONEOS_DEPLOYMENT_TARGET=15.0 MACOSX_DEPLOYMENT_TARGET=12.0
case ${1:-all} in
ios) slices=(ios ios-simulator) ;;
ios-device) slices=(ios) ;;
ios-simulator-arm64) slices=(ios-simulator-arm64) ;;
all) slices=(ios ios-simulator) ;;
*)
    echo "usage: $0 [ios|ios-device|ios-simulator-arm64|all] [debug|release]" >&2
    exit 2
    ;;
esac
profile=${2:-debug}
case $profile in
debug) cargo_profile=(--profile dev) ;;
release)
    export CARGO_PROFILE_RELEASE_OPT_LEVEL=z CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
    cargo_profile=(--release)
    ;;
*)
    echo "unknown Apple core profile: $profile" >&2
    exit 2
    ;;
esac
ffi_features=()
if [[ ${DYAPP_IOS_UI_FIXTURES:-0} == 1 ]]; then
    [[ $profile == debug ]] || exit 2
    [[ ${1:-all} == ios || ${1:-all} == ios-simulator-arm64 ]] || exit 2
    ffi_features=(--features ios-ui-fixtures)
fi
# One slice per platform; lipo merges the architectures of one platform. No associative arrays:
# macOS ships bash 3.2.
targets() {
    case $1 in
    ios) echo aarch64-apple-ios ;;
    ios-simulator) echo aarch64-apple-ios-sim x86_64-apple-ios ;;
    ios-simulator-arm64) echo aarch64-apple-ios-sim ;;
    esac
}

# iOS library-mode bindgen still needs the host macOS dylib. It is not an XCFramework slice.
host=$(rustc -vV | sed -n 's/^host: //p')
# Match the device profile so the bindings see the same conditional exports.
cargo build "${cargo_profile[@]}" --locked -p dyapp-ffi --target "$host" ${ffi_features[@]+"${ffi_features[@]}"}
rm -rf "$out"
mkdir -p "$out/headers"
"build/$host/$profile/uniffi-bindgen" generate --library "build/$host/$profile/libdyapp_ffi.dylib" \
    --language swift --out-dir "$out/swift"
mv -f "$out/swift/dyappFFI.h" "$out/headers/"
mv -f "$out/swift/dyappFFI.modulemap" "$out/headers/module.modulemap"

args=()
for slice in "${slices[@]}"; do
    libs=()
    for target in $(targets "$slice"); do
        cargo rustc "${cargo_profile[@]}" --locked -p dyapp-ffi --lib --crate-type staticlib --target "$target" ${ffi_features[@]+"${ffi_features[@]}"}
        libs+=("build/$target/$profile/libdyapp_ffi.a")
    done
    mkdir -p "$out/$slice"
    lipo -create "${libs[@]}" -output "$out/$slice/libdyapp_ffi.a"
    args+=(-library "$out/$slice/libdyapp_ffi.a" -headers "$out/headers")
done
xcodebuild -create-xcframework "${args[@]}" -output "$out/DyappFFI.xcframework"
