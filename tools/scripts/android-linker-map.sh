#!/bin/bash
# Cargo invokes this wrapper only when an Android reproducibility run requests link maps.
set -euo pipefail

compiler=$1
shift
arguments=("$@")
crate=
target=
while (($# > 0)); do
    case "$1" in
    --crate-name)
        crate=$2
        shift
        ;;
    --target)
        target=$2
        shift
        ;;
    esac
    shift
done
if [[ $crate == dyapp_ffi ]]; then
    case "$target" in
    aarch64-linux-android | x86_64-linux-android)
        arguments+=(-C "link-arg=-Wl,-Map,$DYAPP_ANDROID_LINK_MAPS/$target.map")
        ;;
    esac
fi
exec "$compiler" "${arguments[@]}"
