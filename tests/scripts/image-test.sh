#!/bin/bash
# Runs dyappd:latest as an operator would: read-only root, no capabilities, one volume.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
if [[ ${1:-} == --raw ]]; then
    shift
elif [[ ${DYAPP_VERBOSE:-0} != 1 ]]; then
    exec python3 "$root/tools/scripts/run-check.py" \
        --log-dir "${DYAPP_CHECK_LOG_DIR:-build/check-output}" \
        image-test -- bash "$root/tests/scripts/image-test.sh" --raw "$@"
fi
image=dyappd:latest
if (($#)); then
    if [[ $# != 2 || $1 != --image || -z $2 ]]; then
        echo "Usage: image-test.sh [--image IMAGE]" >&2
        exit 2
    fi
    image=$2
fi
name=dyappd-image-test-$$
cleanup() {
    local image_status=$? cleanup_status=0
    docker rm -f "$name" >/dev/null 2>&1 || true
    docker volume rm -f "$name" >/dev/null || cleanup_status=$?
    if ((image_status != 0)); then exit "$image_status"; fi
    exit "$cleanup_status"
}
trap cleanup EXIT
# A low proof of work keeps keygen fast.
run() {
    docker run --read-only --cap-drop ALL --security-opt no-new-privileges:true \
        --network none -v "$name:/var/lib/dyappd" -e DYAPPD_NETWORK_ID_POW_BITS=8 "$@"
}
if run --rm "$image" >/dev/null 2>&1; then exit 1; fi
run --rm "$image" keygen >/dev/null
run -d --name "$name" "$image" >/dev/null
deadline=$((SECONDS + 30))
ready=false
while remaining=$((deadline - SECONDS)) && ((remaining > 0)) &&
    [[ $(docker inspect -f '{{.State.Running}}' "$name") == true ]]; do
    if probe=$(timeout "${remaining}s" docker exec "$name" dyappd info 127.0.0.1:33445 2>&1); then
        ready=true
        break
    fi
done
if [[ $ready != true ]]; then
    printf 'dyappd image did not answer Info: %s\n' "${probe:-no reply}" >&2
    docker logs "$name" >&2
    exit 1
fi
# Subcommands run in the container as the volume's owner.
docker exec "$name" dyappd deny add 203.0.113.9/24 image test >/dev/null
status=$(docker exec "$name" dyappd status)
grep -qx 'node running' <<<"$status"
grep -qx 'deny_entries 1' <<<"$status"
if docker exec "$name" sh -c true >/dev/null 2>&1; then exit 1; fi
# Drain the producer output so pipefail cannot turn a successful match into SIGPIPE.
docker logs "$name" 2>&1 | grep "listening" >/dev/null || {
    docker logs "$name"
    exit 1
}
test "$(docker inspect -f '{{.State.Running}}' "$name")" = true
docker stop --timeout 30 "$name" >/dev/null
test "$(docker inspect -f '{{.State.ExitCode}}' "$name")" = 0
stopped=0
status=$(run --rm "$image" status) || stopped=$?
test "$stopped" = 3
grep -qx 'node stopped' <<<"$status"
echo "dyappd image runs read-only as 65532 and shuts down cleanly"
