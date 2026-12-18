#!/bin/bash
# Resolve a Docker Hub image from either registry without changing its digest.
set -euo pipefail

repository=${1:?expected a Docker Hub repository path}
digest=${2:?expected a sha256 digest}
if [[ ! $repository =~ ^[a-z0-9._/-]+$ || ! $digest =~ ^sha256:[0-9a-f]{64}$ ]]; then
    echo 'Invalid pinned CI image reference' >&2
    exit 2
fi

for registry in docker.io mirror.gcr.io docker.io mirror.gcr.io; do
    image="$registry/$repository@$digest"
    if docker image inspect "$image" >/dev/null 2>&1 ||
        timeout 90s docker pull "$image" >&2; then
        printf '%s\n' "$image"
        exit 0
    fi
    printf 'Failed to acquire pinned image %s\n' "$image" >&2
done
exit 1
