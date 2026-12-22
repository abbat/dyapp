#!/bin/bash
# GitHub-only observer for an already attested x86_64 release daemon.
set -euo pipefail

reports=$(realpath "$1")
bin=$(realpath "$2")
library=/usr/lib/x86_64-linux-gnu/libmemusage.so
profile=${3:-profiled}
uid=$(id -u)
gid=$(id -g)
test "$(uname -m)" = x86_64
sha=$(sha256sum "$bin/dyappd" | cut -d ' ' -f1)
git rev-parse HEAD >"$reports/harness-source.txt"
getconf GNU_LIBC_VERSION >"$reports/glibc.txt"
uname -srm >"$reports/runner.txt"

run_window() {
    local mode=$1 folder=$2
    local -a variables=(
        "DYAPP_MEMORY_REPORT_DIR=$folder"
        "DYAPP_CHECK_LOG_DIR=$folder/check-output"
    )
    if [[ $mode == profiled ]]; then
        test -r "$library" || return
        variables+=("DYAPP_PLATEAU_GLIBC_PROFILE=$library")
    elif [[ $mode == heaptrack ]]; then
        local preload
        preload=$(dpkg-query -L heaptrack libheaptrack | grep -E '/libheaptrack_preload\.so$' | sort -u) || return
        test -r "$preload" || return
        variables+=("DYAPP_PLATEAU_HEAPTRACK=$preload")
    fi
    # Only the namespace configuration runs as root. The fixture runs with
    # the checkout owner's IDs, an empty inherited environment and loopback.
    sudo unshare --net bash -c '
        set -e
        ip link set lo up
        uid=$1 gid=$2
        shift 2
        exec setpriv --reuid "$uid" --regid "$gid" --clear-groups --no-new-privs "$@"
    ' -- "$uid" "$gid" env -i PATH=/usr/bin:/bin LC_ALL=C.UTF-8 "${variables[@]}" \
        timeout --kill-after=20s 8m python3 -B tests/scripts/network-test.py --plateau "$bin"
}

check_window() {
    local mode=$1 folder=$2
    local -a observations=("$folder"/memory-plateau-*.json)
    test "${#observations[@]}" -eq 1 && jq -e --arg sha "$sha" --arg mode "$mode" '
        .binary_sha256 == $sha and .duration_limit_seconds == 300
        and .measured_seconds >= 300 and .growth_limit == 0.1
        and .rounds >= 2 and .rounds == (.samples | length) and (.nodes | length) == 3
        and all(.samples[];
            (.rss_kib | length == 3 and all(.[]; . > 0))
            and (if $mode == "profiled" then
                     (.live_glibc_bytes | length == 3 and all(.[]; . > 0))
                 elif $mode == "heaptrack" then
                     (.heaptrack_trace_bytes | length == 3 and all(.[]; . > 0 and . < 536870912))
                 else
                     (has("live_glibc_bytes") or has("heaptrack_trace_bytes")) | not
                 end))
    ' "${observations[0]}" >/dev/null
}

shopt -s nullglob
result=0
for mode in baseline "$profile"; do
    for attempt in 1 2; do
        directory="$reports/$mode-$attempt"
        mkdir "$directory"
        status=0
        run_window "$mode" "$directory" >"$directory/window.log" 2>&1 || status=$?
        printf '%s\n' "$status" >"$directory/exit-status.txt"
        if ! check_window "$mode" "$directory"; then
            printf 'Incomplete %s window %s\n' "$mode" "$attempt" >&2
            result=1
        elif [[ "$status" != 0 ]]; then
            printf 'Failed %s window %s (status %s)\n' "$mode" "$attempt" "$status" >&2
            result=1
        else
            printf 'OK %s window %s\n' "$mode" "$attempt"
        fi
    done
done
exit "$result"
