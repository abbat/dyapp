#!/bin/bash
# Fetch the official Linux x86-64 release asset for CI.
set -euo pipefail

output=${1:?usage: fetch-actionlint.sh OUTPUT_DIRECTORY}
archive="$output/actionlint.tar.gz"
url=https://github.com/rhysd/actionlint/releases/download/v1.7.12/actionlint_1.7.12_linux_amd64.tar.gz
sha256=8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8
mkdir -p "$output"
if ! curl --retry 5 --retry-all-errors --retry-max-time 120 --max-time 30 -fsSL -o "$archive" "$url"; then
    printf 'Failed to download pinned actionlint from %s\n' "$url" >&2
    exit 1
fi
printf '%s  %s\n' "$sha256" "$archive" | sha256sum --check
tar -xzf "$archive" -C "$output" actionlint
