#!/bin/bash
# Rust workspace checks. CI runs them directly on the runner; locally they run inside the dev
# image (tools/docker/compose.dev.yml), whose environment keeps cargo offline.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
excluded='/registry/|/dyapp[.]uniffi[.]rs$' # dependency sources and the generated scaffold
# The cov-* steps share one instrumented build: compiled once by cov-build, reused by cov-test,
# network and cov-report (each step re-derives the same environment).
instrument() {
    # Once per process: show-env sets RUSTC_WRAPPER to cargo-llvm-cov itself, and a nested
    # show-env (step coverage runs three steps) recurses through that wrapper.
    [[ -n ${CARGO_LLVM_COV_SHOW_ENV:-} ]] && return
    export CARGO_TARGET_DIR=build/llvm-cov-target
    eval "$(cargo llvm-cov show-env --sh)"
}
# Practice B5: nextest retries failures (.config/nextest.toml); nextest skips doctests.
tests() {
    cargo nextest run --workspace --all-features --locked --no-tests fail
    cargo test --workspace --all-features --locked --doc
    python3 -B tests/scripts/check-flaky.py --raw build/nextest/default/junit.xml
}
check() {
    local name=$1
    shift
    python3 -B tools/scripts/run-check.py --log-dir "${DYAPP_CHECK_LOG_DIR:-build/check-output}" \
        "$name" -- "$@"
}
cargo_locks() {
    local locks
    locks=$(git ls-files '*Cargo.lock') || return
    if [[ ! $locks =~ [^[:space:]] ]]; then
        echo "No tracked Cargo.lock files found" >&2
        return 2
    fi
    printf '%s\n' "$locks"
}
# Bound compiler analysis stacks; the pinned toolchain exceeds its defaults here.
compiler_stack() (
    ulimit -s 65536
    export RUST_MIN_STACK=134217728
    "$@"
)
cargo_mutants() {
    local cfg
    local -a platform_filter=()
    cfg=$(rustc --print cfg ${CARGO_BUILD_TARGET:+--target="$CARGO_BUILD_TARGET"}) || return
    if [[ $cfg == *'target_os="linux"'* ]]; then
        # cargo-mutants enumerates these Windows-only implementations on Linux.
        platform_filter=(
            --exclude-re '^rust/bootstrap/src/media/files\.rs(:[0-9]+:[0-9]+)?: replace (publish_file_windows -> io::Result<\(\)> with Ok\(\(\)\)|(== with !=|\| with [&^]) in publish_file_windows)$'
            --exclude-re '^rust/bootstrap/src/storage\.rs(:[0-9]+:[0-9]+)?: replace free_platform(_with)? -> Result<u64> with Ok\([01]\)$'
        )
    fi
    cargo mutants "$@" "${platform_filter[@]}"
}
step() {
    case "$1" in
    quality)
        check batches python3 -B tests/scripts/check-batches.py --raw --report build/batches.json
        step android-lint
        check adr python3 -B tests/scripts/check-adr.py --raw
        check dependency-age python3 -B tests/scripts/check-dependency-age.py --raw
        check advisory-ignores python3 -B tests/scripts/check-advisory-ignores.py --raw
        check triggers python3 -B tests/scripts/triggers.py --raw
        check security-evidence python3 -B tests/scripts/check-security-evidence.py --raw
        check sql-format python3 -B tests/scripts/check-sql-format.py
        check sql-identifiers python3 -B tests/scripts/check-sql-identifiers.py
        check node-service python3 -B tests/scripts/check-node-service.py
        check docs-sync python3 -B tests/scripts/docs-sync.py --raw
        check actionlint actionlint
        check zizmor zizmor --offline --no-progress .github
        # Secrets in the whole git history (CI checks out with fetch-depth 0).
        check gitleaks env GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=safe.directory \
            GIT_CONFIG_VALUE_0="$PWD" gitleaks git --no-banner --redact --verbose .
        check typos typos
        check taplo taplo fmt --check
        step web-check
        check rumdl rumdl check --color never --no-cache .
        check hadolint hadolint --no-color tools/docker/Dockerfile.* tests/docker/Dockerfile.*
        step proto-check
        check shellcheck shellcheck tests/scripts/*.sh tools/scripts/*.sh tools/build-scripts/*.sh
        check shfmt shfmt -d tests/scripts/*.sh tools/scripts/*.sh tools/build-scripts/*.sh
        check python-tests env PYTHONPATH="$PWD/tests/scripts${PYTHONPATH:+:$PYTHONPATH}" \
            python3 -B -m unittest discover -s tests -p 'test_*.py' -v
        step python-check
        step swift-check
        step fmt
        step unused-dependencies
        check connection-limits cargo test --manifest-path vendor/libp2p-connection-limits-0.7.0/Cargo.toml --locked final_close_removes_peer_entry_without_creating_an_unknown_peer
        check rust-test cargo test --manifest-path tools/rust-functions/Cargo.toml --locked
        check clippy cargo clippy --manifest-path tools/rust-functions/Cargo.toml --all-targets --locked -- -D warnings
        step unused-public
        # Lint only: the tests run in the coverage build (CI job core, `make test` locally).
        check clippy python3 -B tests/scripts/check-rust-complexity.py --raw
        check panics python3 -B tests/scripts/check-panics.py --raw
        check clock python3 -B tests/scripts/check-clock.py
        check untrusted-inputs python3 -B tests/scripts/check-untrusted-inputs.py
        step rustdoc
        ;;
    unused-dependencies)
        local locks lock
        locks=$(cargo_locks)
        while read -r lock; do
            echo "Checking $lock"
            # The child shell expands its positional parameter.
            # shellcheck disable=SC2016
            check cargo-shear bash -c 'cd "$(dirname "$1")" && cargo shear --locked --format=json' _ "$lock"
        done <<<"$locks"
        ;;
    audit)
        local locks lock
        locks=$(cargo_locks)
        while read -r lock; do
            echo "Auditing $lock"
            # The child shell expands its positional parameter.
            # shellcheck disable=SC2016
            check cargo-audit bash -c \
                'echo "Lockfile: $1"; cargo audit --file "$1"' _ "$lock"
        done <<<"$locks"
        ;;
    unused-public)
        compiler_stack check unused-public python3 -B tests/scripts/check-unused-public.py --raw
        ;;
    rustdoc)
        compiler_stack check rustdoc env RUSTDOCFLAGS='-D warnings' cargo doc --workspace --all-features --locked --no-deps
        ;;
    swift-check)
        check swiftlint swiftlint lint --strict --quiet --no-cache clients/ios
        check swift-format bash tests/scripts/swift-format.sh lint
        ;;
    python-format)
        ruff format --no-cache tests tools
        ;;
    python-check)
        check ruff-format ruff format --check --no-cache tests tools
        check flake8 python3 -m flake8 tests tools
        check mypy python3 -B tools/scripts/check-python-types.py
        check noqa python3 -B tests/scripts/check-noqa.py tests tools
        check python-unused python3 -B tests/scripts/check-python-unused.py
        ;;
    proto-check)
        check buf buf lint proto
        check buf-format buf format proto --diff --exit-code
        ;;
    proto-format)
        buf format proto --write
        ;;
    web-check)
        check biome biome check --error-on-warnings --colors=off clients/desktop clients/android/prototype tools/web-lint
        check typescript tsc --allowJs --checkJs --noEmit --strict --target es2022 \
            --module esnext --lib es2022,dom,esnext.disposable --pretty false clients/desktop/ui/*.js
        check web-unused node tools/web-lint/check-unused.mjs
        check web-css node tools/web-lint/check-css.mjs
        check web-css-fixtures node tools/web-lint/css-fixtures.mjs
        check web-profile-view-fixtures node --test --test-reporter=spec tools/web-lint/profile-view-fixtures.mjs
        check web-received-view-fixtures node --test --test-reporter=spec tools/web-lint/received-view-fixtures.mjs tools/web-lint/native-window-fixtures.mjs tools/web-lint/native-dispatch-fixtures.mjs
        check web-search-recovery-fixtures node --test --test-reporter=spec tools/web-lint/search-recovery-fixtures.mjs
        check web-translations python3 -B tests/scripts/check-desktop-translations.py --raw
        check translations python3 -B tools/scripts/generate-translations.py --check
        check ui-copy python3 -B tests/scripts/check-ui-copy.py
        check design-tokens python3 -B tools/scripts/design_tokens.py --check
        check design-token-policy python3 -B tools/scripts/check_design_token_policy.py
        check design-token-policy-fixtures python3 -B tools/scripts/test_design_token_policy.py
        check design-token-fixtures python3 -B tools/scripts/test_design_tokens.py
        ;;
    web-format)
        biome format --write clients/desktop clients/android/prototype tools/web-lint
        biome check --write --colors=off clients/desktop clients/android/prototype tools/web-lint
        ;;
    fmt-write)
        cargo fmt --all
        cargo fmt --manifest-path clients/linux/Cargo.toml
        cargo fmt --manifest-path clients/windows/Cargo.toml
        cargo fmt --manifest-path clients/macos/Cargo.toml
        cargo fmt --manifest-path tools/rust-functions/Cargo.toml
        cargo clippy --fix --allow-dirty --allow-staged --all-targets --all-features --locked --offline
        cargo clippy --fix --allow-dirty --allow-staged --all-targets --all-features --locked --offline --manifest-path tools/rust-functions/Cargo.toml
        python3 -B tests/scripts/desktop-rust-format.py write
        ;;
    fmt)
        check rustfmt cargo fmt --all -- --check
        check rustfmt cargo fmt --manifest-path clients/linux/Cargo.toml -- --check
        check rustfmt cargo fmt --manifest-path clients/windows/Cargo.toml -- --check
        check rustfmt cargo fmt --manifest-path clients/macos/Cargo.toml -- --check
        check rustfmt cargo fmt --manifest-path tools/rust-functions/Cargo.toml -- --check
        check rustfmt python3 -B tests/scripts/desktop-rust-format.py check
        ;;
    kotlin-format)
        bash tests/scripts/kotlin-format.sh format
        ;;
    android-lint)
        # Both checks run even if the first fails: one pass reports every Android finding.
        local status=0
        check repository python3 -B tests/scripts/check-repository.py --raw || status=1
        check detekt bash tests/scripts/kotlin-format.sh lint || status=1
        return "$status"
        ;;
    test) tests ;;
    cov-build)
        instrument
        cargo llvm-cov clean --workspace
        # Same unit graph as cov-test, so the tests reuse every artifact.
        cargo test --workspace --all-features --locked --no-run
        ;;
    cov-test)
        instrument
        tests
        ;;
    cov-report)
        instrument
        local report_dir="build/coverage${COVERAGE_RUN_ID:+.$COVERAGE_RUN_ID}"
        mkdir -p "$report_dir"
        cargo llvm-cov report --json --summary-only --ignore-filename-regex "$excluded" \
            --output-path "$report_dir/coverage.json"
        cargo llvm-cov report --lcov --ignore-filename-regex "$excluded" \
            --output-path "$report_dir/coverage.lcov"
        cargo llvm-cov report --ignore-filename-regex "$excluded" >"$report_dir/coverage.txt"
        test -s "$report_dir/coverage.txt"
        python3 tests/scripts/check-coverage.py --raw "$report_dir/coverage.json" "$report_dir/coverage.lcov"
        echo "Coverage artifacts: $report_dir"
        ;;
    coverage)
        step cov-build
        step cov-test
        step cov-report
        ;;
    mutants)
        # Practice B2: every mutant in Rust code changed since MUTANTS_BASE must be caught.
        local base=${MUTANTS_BASE:-origin/main} src=build/mutants-src
        # A push that creates a branch (zeros) or is forced (the old head is gone).
        git -c safe.directory="$PWD" cat-file -e "$base^{commit}" 2>/dev/null || base=origin/main
        rm -rf "$src" build/mutants-tmp
        mkdir -p "$src" build/mutants-tmp
        git -c safe.directory="$PWD" diff --no-ext-diff --no-color "$base" -- '*.rs' \
            >build/mutants.diff
        # Tracked files but .beads: ignored and beads files may be private to the host user.
        git -c safe.directory="$PWD" ls-files -z -- ':!.beads' |
            tar --null --ignore-failed-read -T - -cf - | tar -xf - -C "$src"
        TMPDIR=$PWD/build/mutants-tmp cargo_mutants --dir "$src" --output build \
            --in-diff build/mutants.diff
        ;;
    mutants-full)
        cargo_mutants --workspace --shard "${SHARD:?shard partition required (index/count)}" \
            --sharding round-robin -j 2 --output build
        ;;
    fuzz | fuzz-build)
        # Practice B4: each target (FUZZ_TARGETS, default all) for FUZZ_SECONDS on tests/fuzz/corpus.
        # libFuzzer runs the corpus first, so a saved crash is a regression test. New inputs go
        # to build/fuzz-corpus, crashes to build/fuzz-artifacts.
        local seconds=${FUZZ_SECONDS:-60} target host targets binary_dir
        if [[ -n ${FUZZ_BINARY_DIR:-} ]]; then
            : "${FUZZ_TARGETS:?select a target from the supplied fuzz binaries}"
            binary_dir=$(realpath -e -- "$FUZZ_BINARY_DIR")
        fi
        cd tests/fuzz
        targets=${FUZZ_TARGETS:-$(cargo fuzz list --fuzz-dir .)}
        if [[ ! $targets =~ [^[:space:]] ]]; then
            echo "No fuzz targets selected" >&2
            return 2
        fi
        # The targets' node stores live here, off the small /tmp of the dev container.
        rm -rf ../../build/fuzz-tmp
        mkdir -p ../../build/fuzz-tmp
        export TMPDIR=$PWD/../../build/fuzz-tmp
        if [[ -z ${FUZZ_BINARY_DIR:-} ]]; then
            # cargo-fuzz defaults to the triple it was built for, musl in CI.
            host=$(rustc -vV | sed -n 's/^host: //p')
            binary_dir=../../build/fuzz/$host/release
            local -a build=(cargo fuzz build --fuzz-dir . -s none --target "$host" --target-dir ../../build/fuzz)
            if [[ -n ${FUZZ_TARGETS:-} ]]; then
                for target in $targets; do
                    "${build[@]}" "$target"
                done
            else
                "${build[@]}"
            fi
        fi
        if [[ $1 == fuzz-build ]]; then
            local -a binaries
            mapfile -t binaries <<<"$targets"
            tar -cf ../../build/fuzz-binaries.tar -C "$binary_dir" -- "${binaries[@]}"
            return
        fi
        for target in $targets; do
            mkdir -p "../../build/fuzz-corpus/$target" "../../build/fuzz-artifacts/$target"
            mkdir -p "../../build/fuzz-output"
            local -a limits=()
            [[ $target == sticker_webp ]] && limits=(-max_len=262144)
            [[ $target == chat_body ]] && limits=(-max_len=102400)
            [[ $target == profile_link ]] && limits=(-max_len=4096)
            [[ $target == safety_qr ]] && limits=(-max_len=589829)
            [[ $target == keypackage ]] && limits=(-max_len=20480)
            [[ $target == client_replies || $target == deny_reply || $target == media_reply ]] && limits=(-max_len=1089536)
            local -a saved=("corpus/$target")
            if [[ $target == reaction_body ]]; then
                cp -f "seeds/$target.hex" "../../build/fuzz-corpus/$target/valid-add"
                saved=()
            fi
            # The binary itself: `cargo fuzz run` writes into the read-only tests/fuzz/artifacts.
            "$binary_dir/$target" \
                "../../build/fuzz-corpus/$target" "${saved[@]}" \
                -max_total_time="$seconds" -rss_limit_mb=4096 "${limits[@]}" \
                -artifact_prefix="../../build/fuzz-artifacts/$target/" 2>&1 |
                tee "../../build/fuzz-output/$target.log"
            grep -q 'Done [0-9][0-9]* runs in ' "../../build/fuzz-output/$target.log"
        done
        ;;
    network)
        # Real dyappd peers on the loopback; dyappd is also the client. cov-build already
        # built it (cargo test builds a package's binaries when it has integration tests); a
        # separate `cargo build -p` would select different features and recompile crates.
        instrument
        python3 tests/scripts/network-test.py --raw --local "$CARGO_TARGET_DIR/debug"
        ;;
    memory)
        # Release binaries, as deployed: resident memory must level off under repeated load.
        cargo build --release -p dyapp-bootstrap --bins --locked
        python3 tests/scripts/network-test.py --raw --plateau "${CARGO_TARGET_DIR:-build}/release"
        ;;
    rehearsal)
        # Release binaries of REHEARSAL_FROM (a commit before a store-format step) and of
        # this tree, upgraded with production defaults; about three storage trust periods.
        local old=$PWD/build/tmp/rehearsal-old target=${CARGO_TARGET_DIR:-$PWD/build}
        cargo build --release -p dyapp-bootstrap --bins --locked
        rm -rf "$old" && mkdir -p "$old"
        git -c safe.directory="$PWD" archive "${REHEARSAL_FROM:?git ref required}" |
            tar -x -C "$old"
        cargo build --release -p dyapp-bootstrap --bin dyappd --locked \
            --manifest-path "$old/Cargo.toml" --target-dir "$target/rehearsal-old"
        python3 tests/scripts/rehearsal.py --raw "$target/rehearsal-old/release" "$target/release"
        ;;
    security)
        local locks lock mode=--locked
        if [[ -d /opt/advisory-dbs ]]; then
            # The dev image ships the advisory DB; --frozen also skips fetching it. The workspace
            # is read-only, and without --locked cargo metadata rewrites Cargo.lock.
            check advisory-cache bash -c \
                'mkdir -p /tmp/ai && cp -rf /opt/advisory-dbs /tmp/ai/advisory-dbs'
            for database in /tmp/ai/advisory-dbs/advisory-db-*; do
                check advisory-db git -C "$database" log -1 --format="advisory DB: %H %cI"
            done
            mode=--frozen
        fi
        locks=$(cargo_locks)
        while read -r lock; do
            echo "Checking ${lock%Cargo.lock}Cargo.toml"
            # The child shell expands its positional parameters.
            # shellcheck disable=SC2016
            check cargo-deny bash -c \
                'echo "Manifest: $2"; cargo deny "$1" --manifest-path "$2" --config deny.toml check advisories bans licenses sources' \
                _ "$mode" "${lock%Cargo.lock}Cargo.toml"
        done <<<"$locks"
        ;;
    *)
        echo "Unknown step: $1" >&2
        exit 2
        ;;
    esac
}
if [[ ${1:-} != --raw ]]; then
    stage=${1:?step required: quality|android-lint|build|test|coverage|cov-build|cov-test|cov-report|mutants|mutants-full|fuzz|fuzz-build|network|memory|rehearsal|security|audit|unused-dependencies}
    case "$stage" in
    quality | fmt | fmt-write | web-check | web-format | swift-check | python-check | python-format | kotlin-format | unused-public | unused-dependencies | rustdoc | android-lint | security | audit) exec bash "$0" --raw "$@" ;;
    build) policy=rust-build ;;
    test | cov-build | cov-test) policy=rust-test ;;
    coverage | cov-report) policy=rust-coverage ;;
    mutants | mutants-full) policy=rust-mutants ;;
    fuzz | fuzz-build) policy=rust-fuzz ;;
    network | memory | rehearsal) policy=rust-network ;;
    *) policy=rust-build ;;
    esac
    check "$policy" bash "$0" --raw "$@"
    exit
fi
shift
step "${1:?step required}"
