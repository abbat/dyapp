#!/bin/bash
# Prepares a GitHub-hosted Ubuntu runner to run the checks without Docker. CI only: it installs
# system packages with sudo. The package lists mirror tools/docker/Dockerfile.dev and Dockerfile.linux-test.
set -euo pipefail
# GitHub release downloads can fail transiently with nonstandard HTTP statuses.
curl() {
    local result=0
    command curl --retry 7 --retry-all-errors "$@" || result=$?
    if ((result != 0)); then
        # Every caller passes a public pinned URL last; never include environment credentials.
        printf 'Pinned download failed (curl exit %s): %s\n' "$result" "${!#}" >&2
    fi
    return "$result"
}
toolchain=1.99.0
case "${1:?usage: ci-setup.sh rust|linux|rust-build|linux-build}" in
rust | rust-build)
    packages=(build-essential pkg-config protobuf-compiler libssl-dev)
    components=()
    if [[ $1 == rust ]]; then
        packages+=(python3-flake8 python3-yaml python3-pyflakes shellcheck)
        components=(--component "rustfmt,clippy,llvm-tools-preview")
    fi
    ;;
linux | linux-build)
    packages=(build-essential pkg-config libssl-dev libgtk-3-dev libwebkit2gtk-4.1-dev libxdo-dev
        libayatana-appindicator3-dev librsvg2-dev libdbus-1-dev)
    components=()
    if [[ $1 == linux ]]; then
        packages+=(xvfb xauth dbus-x11 gnome-keyring libsecret-tools imagemagick xdotool)
        components=(--component "rustfmt,clippy")
    fi
    ;;
*)
    echo "Unknown target: $1" >&2
    exit 2
    ;;
esac
# All prerequisites come from Ubuntu. Keep runner-provisioned third-party sources
# out of both operations so an unrelated repository failure cannot block setup.
ubuntu_sources=(
    -o Dir::Etc::sourcelist=/etc/apt/sources.list.d/ubuntu.sources
    -o Dir::Etc::sourceparts=-
)
test -s /etc/apt/sources.list.d/ubuntu.sources
sudo apt-get "${ubuntu_sources[@]}" update -q
sudo apt-get "${ubuntu_sources[@]}" install -y -q --no-install-recommends "${packages[@]}"
if [[ $1 == linux ]]; then
    # axe-core 4.14.0 from npm for the UI test's accessibility audit, the same checksum as
    # tests/docker/Dockerfile.linux-test.
    tmp=$(mktemp -d)
    curl -fsSL -o "$tmp/axe.tgz" https://registry.npmjs.org/axe-core/-/axe-core-4.14.0.tgz
    echo '2277b0a3ef47af9b52497faa3e71598e86e0a0e5e6eb295207a5657ede4709af  '"$tmp/axe.tgz" | sha256sum -c -
    sudo mkdir -p /opt/axe-core
    sudo tar -xzf "$tmp/axe.tgz" -C /opt/axe-core --strip-components=1 package/axe.min.js
    rm -rf "$tmp"
fi
if [[ $1 == rust ]]; then
    # Official actionlint 1.7.12, the same image digest as tools/docker/Dockerfile.dev.
    container=$(docker create rhysd/actionlint@sha256:b1934ee5f1c509618f2508e6eb47ee0d3520686341fec936f3b79331f9315667)
    sudo docker cp "$container:/usr/local/bin/actionlint" /usr/local/bin/actionlint
    docker rm "$container" >/dev/null
    # Official gitleaks 8.30.1, the same image digest as tools/docker/Dockerfile.dev.
    container=$(docker create zricethezav/gitleaks@sha256:c00b6bd0aeb3071cbcb79009cb16a60dd9e0a7c60e2be9ab65d25e6bc8abbb7f)
    sudo docker cp "$container:/usr/bin/gitleaks" /usr/local/bin/gitleaks
    docker rm "$container" >/dev/null
    # Same pinned wheel and checksum as Docker; no pip or Python environment changes.
    sudo python3 -B tools/build-scripts/install-ruff.py /usr/local/bin/ruff
    sudo python3 -B tools/scripts/fetch-vulture.py /opt/dyapp-vulture.whl
    sudo python3 -B tools/build-scripts/install-mypy.py /opt/dyapp-python-types
    # typos 1.50.3, taplo 0.10.0, cargo-shear 1.14.0, SwiftLint 0.65.1, detekt 1.23.8, zizmor 1.30.1, age 1.3.2,
    # Biome 2.6.3, rumdl 0.3.1, hadolint 2.15.1, buf 1.75.0 and shfmt 3.11.0 release binaries, the same checksums as
    # tools/docker/Dockerfile.dev. detekt runs on the runner's Java.
    tmp=$(mktemp -d)
    curl -fsSL -o "$tmp/biome" https://github.com/biomejs/biome/releases/download/%40biomejs%2Fbiome%402.6.3/biome-linux-x64-musl
    curl -fsSL -o "$tmp/rumdl.tgz" https://github.com/rvben/rumdl/releases/download/v0.3.1/rumdl-v0.3.1-x86_64-unknown-linux-musl.tar.gz
    curl -fsSL -o "$tmp/hadolint" https://github.com/hadolint/hadolint/releases/download/v2.15.1/hadolint-linux-x86_64
    curl -fsSL -o "$tmp/buf" https://github.com/bufbuild/buf/releases/download/v1.75.0/buf-Linux-x86_64
    curl -fsSL -o "$tmp/typos.tgz" https://github.com/crate-ci/typos/releases/download/v1.50.3/typos-v1.50.3-x86_64-unknown-linux-musl.tar.gz
    curl -fsSL -o "$tmp/taplo.gz" https://github.com/tamasfe/taplo/releases/download/0.10.0/taplo-linux-x86_64.gz
    curl -fsSL -o "$tmp/shear.tgz" https://github.com/Boshen/cargo-shear/releases/download/v1.14.0/cargo-shear-x86_64-unknown-linux-musl.tar.gz
    curl -fsSL -o "$tmp/swiftlint.zip" https://github.com/realm/SwiftLint/releases/download/0.65.1/swiftlint_linux_amd64.zip
    curl -fsSL -o "$tmp/zizmor.tgz" https://github.com/zizmorcore/zizmor/releases/download/v1.30.1/zizmor-x86_64-unknown-linux-gnu.tar.gz
    curl -fsSL -o "$tmp/detekt-cli.jar" https://repo.maven.apache.org/maven2/io/gitlab/arturbosch/detekt/detekt-cli/1.23.8/detekt-cli-1.23.8-all.jar ||
        curl -fsSL -o "$tmp/detekt-cli.jar" https://maven-central.storage-download.googleapis.com/maven2/io/gitlab/arturbosch/detekt/detekt-cli/1.23.8/detekt-cli-1.23.8-all.jar
    curl -fsSL -o "$tmp/detekt-formatting.jar" https://repo.maven.apache.org/maven2/io/gitlab/arturbosch/detekt/detekt-formatting/1.23.8/detekt-formatting-1.23.8.jar ||
        curl -fsSL -o "$tmp/detekt-formatting.jar" https://maven-central.storage-download.googleapis.com/maven2/io/gitlab/arturbosch/detekt/detekt-formatting/1.23.8/detekt-formatting-1.23.8.jar
    curl -fsSL -o "$tmp/age.tgz" https://github.com/FiloSottile/age/releases/download/v1.3.2/age-v1.3.2-linux-amd64.tar.gz
    curl -fsSL -o "$tmp/shfmt" https://github.com/mvdan/sh/releases/download/v3.11.0/shfmt_v3.11.0_linux_amd64
    curl -fsSL -o "$tmp/hawk.tgz" https://github.com/astral-sh/hawk/releases/download/0.1.17/cargo-hawk-x86_64-unknown-linux-gnu.tar.gz
    (cd "$tmp" && printf '%s\n' 'aca6b5d546307092b8d0a8e0a89dd80f9da51f2f7617c5e45c5607c1684ffbf2  typos.tgz' \
        '8fe196b894ccf9072f98d4e1013a180306e17d244830b03986ee5e8eabeb6156  taplo.gz' \
        '9004df4eb031a456026c4326ae0d0ce545321527a67be90f4524c1be729dc40e  shear.tgz' \
        'caeed6f4a679c35539ffaf124f6c4ab4a8416917f7d8796279dc52b74026059d  swiftlint.zip' \
        'e65324f4430c2717591937edcec90ccbefaf14c174f8ec9415e03ca875b46e1a  zizmor.tgz' \
        '3afe89a11120303c73c9bdda3d8fe558dd9070a6937d27819ddc04b275381245  detekt-cli.jar' \
        'a18a3f680d232ad746ccec3d5a251776ce39131b395c455b92e1bb0a9e8fb6ba  detekt-formatting.jar' \
        'cbe24006683f8eb669266162894b9a522a1af52f2665fbc63a4bb032ed26ac10  age.tgz' \
        '1904ec6bac715c1d05cd7f6612eec8f67a625c3749cb327e5bfb4127d09035ff  shfmt' \
        'fd1249e77e57c21d6e5e6c1102f2f19ee5fda140b6126f6ff24a70e789a5d526  biome' \
        '81a389a894f3e22233b9e94f385d784744362ee7ed3fffde532ea6f1c9b392fd  rumdl.tgz' \
        'c7187db94eeeeca956519a6af171adc31453941a1e777961f6e680f697c8c507  hadolint' \
        'fad1e38d6909bbb583a4da81d8c02a01046e2cd663bde7e337dd24277393764b  buf' \
        'f5a76a43aa6be1e55e44f5eac13310193ba77729673799250065f1d201018016  hawk.tgz' | sha256sum -c -)
    tar -xzf "$tmp/typos.tgz" -C "$tmp" ./typos
    tar -xzf "$tmp/rumdl.tgz" -C "$tmp" rumdl
    tar -xzf "$tmp/shear.tgz" -C "$tmp" cargo-shear
    tar -xzf "$tmp/hawk.tgz" -C "$tmp" --strip-components=1
    tar -xzf "$tmp/zizmor.tgz" -C "$tmp" zizmor
    tar -xzf "$tmp/age.tgz" -C "$tmp" --strip-components=1 age/age age/age-keygen
    gunzip "$tmp/taplo.gz"
    unzip -p "$tmp/swiftlint.zip" swiftlint-static >"$tmp/swiftlint"
    sudo install -m 755 "$tmp/typos" "$tmp/taplo" "$tmp/cargo-shear" "$tmp/swiftlint" \
        "$tmp/zizmor" "$tmp/age" "$tmp/age-keygen" "$tmp/biome" "$tmp/rumdl" "$tmp/hadolint" "$tmp/buf" \
        "$tmp/shfmt" "$tmp/cargo-hawk" "$tmp/cargo-hawk-driver" "$tmp/cargo-hawk-rustdoc" /usr/local/bin/
    sudo install -m 644 "$tmp/detekt-cli.jar" "$tmp/detekt-formatting.jar" /usr/local/lib/
    # The platform package contains the native compiler plus matching standard libraries.
    curl -fsSL -o "$tmp/typescript.tgz" https://registry.npmjs.org/@typescript/typescript-linux-x64/-/typescript-linux-x64-7.0.2.tgz
    echo '11875fd9c360eeb8025899f109d27e177577f4ef2285bdfb78702ed4b2bca00162ce04d06cf38aef31c75db3edf2b5f6e023aa3835de237b087f47c25c6ec7fc  '"$tmp/typescript.tgz" | sha512sum -c -
    sudo mkdir -p /opt/typescript
    sudo tar -xzf "$tmp/typescript.tgz" -C /opt/typescript --strip-components=2 package/lib
    echo /opt/typescript >>"${GITHUB_PATH:?GitHub Actions only}"
    # Same Node 24.22.2 image and locked checker dependencies as Docker preparation.
    container=$(docker create node@sha256:01d566e8d94d8c619591d78652babfccd3c6992a3dffa9ed5ab39e11cf6c70e9)
    sudo docker cp "$container:/usr/local/bin/node" /usr/local/bin/node
    sudo docker cp "$container:/usr/local/lib/node_modules/npm" /opt/web-lint-npm
    docker rm "$container" >/dev/null
    mkdir -p "$tmp/web-lint"
    cp -f tools/web-lint/package.json tools/web-lint/package-lock.json "$tmp/web-lint/"
    /usr/local/bin/node /opt/web-lint-npm/bin/npm-cli.js ci --prefix "$tmp/web-lint" --ignore-scripts --no-audit --no-fund
    echo /usr/local/bin >>"$GITHUB_PATH"
    sudo cp -rf "$tmp/web-lint" /opt/web-lint
    rm -rf "$tmp"
fi
rustup toolchain install "$toolchain" --profile minimal "${components[@]}"
echo "RUSTUP_TOOLCHAIN=$toolchain" >>"${GITHUB_ENV:?GitHub Actions only}"
