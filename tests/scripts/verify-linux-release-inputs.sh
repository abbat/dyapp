#!/bin/bash
# Match the rehearsal's exact Linux client inventory before installing anything.
set -euo pipefail

cd "$1"
version=$2
deb="dyapp_${version}_amd64.deb"
archive="dyapp-${version}-x86_64-linux-gnu.tar.gz"
export LC_ALL=C
shopt -s dotglob nullglob
files=(*)
if [[ ${#files[@]} != 3 || ! -f $deb || -L $deb ||
    ! -f $archive || -L $archive || ! -f SHA256SUMS || -L SHA256SUMS ]]; then
    echo "Expected exactly the release DEB, tarball and SHA256SUMS" >&2
    exit 1
fi
sha256sum -- "$deb" "$archive" | cmp SHA256SUMS -
