#!/bin/bash
# Interpret only completed, pre-shutdown prefixes of the fixture's Heaptrack traces.
set -euo pipefail

report=$(realpath "$1")
bin=$(realpath "$2")
symbols=$(realpath "$3")
interpreter=$(dpkg-query -L heaptrack libheaptrack | grep -E '/heaptrack_interpret$' | sort -u)
test -x "$interpreter"
test -s "$symbols"

build_id() {
    readelf --notes "$1" | awk '/Build ID:/ {print $3}'
}

exact_id=$(build_id "$bin/dyappd")
test -n "$exact_id"
test "$exact_id" = "$(build_id "$symbols")"
sha256sum "$bin/dyappd" "$symbols" >"$report/symbol-pair.sha256"

# The recorder has exited. The interpreter resolves module names at the paths
# recorded in the trace. Make the symbol image read-only and restore the exact
# executable after interpretation, including on failure.
mv "$bin/dyappd" "$bin/dyappd.measured"
trap 'mv -f "$bin/dyappd.measured" "$bin/dyappd"' EXIT
install -m 0444 "$symbols" "$bin/dyappd"

shopt -s nullglob
for folder in "$report"/heaptrack-{1,2}; do
    observations=("$folder"/memory-plateau-*.json)
    test "${#observations[@]}" -eq 1
    for index in 0 1 2; do
        port=$((7071 + index))
        trace="$folder/heap-$port.raw"
        early=$(jq -er --argjson index "$index" '.samples[0].heaptrack_trace_bytes[$index] | select(. > 0)' "${observations[0]}")
        late=$(jq -er --argjson index "$index" '.samples[-1].heaptrack_trace_bytes[$index] | select(. > 0)' "${observations[0]}")
        test "$late" -gt "$early"
        test "$(stat -c %s "$trace")" -ge "$late"
        for point in early late; do
            limit=${!point}
            head -c "$limit" "$trace" | sed '$d' | "$interpreter" | gzip -n >"$folder/heap-$port-$point.gz"
        done
        heaptrack_print --file "$folder/heap-$port-late.gz" --diff "$folder/heap-$port-early.gz" \
            --print-leaks=1 --print-peaks=0 --print-allocators=0 --print-temporary=0 \
            >"$folder/heap-$port-growth.txt"
        gzip -dc "$folder/heap-$port-late.gz" |
            awk '/dyapp_bootstrap|dyappd::/ { symbolic = 1 } END { exit !symbolic }'
        gzip -n "$trace"
    done
done
