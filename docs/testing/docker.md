# Docker Testing Guide

Run code quality checks and tests in isolated Docker containers.

The lightweight `dyapp:prototype` image runs WebKitGTK under Xvfb. It installs `ca-certificates`
explicitly for the pinned axe-core HTTPS download: `--no-install-recommends` does not supply CA
roots with curl. TLS verification and the archive checksum remain mandatory.
The prepared dev image retries transient tooling download failures, including HTTP 429,
within curl's retry budget. It verifies the pinned checksums before using the tools.

## Executable scratch space

Checks that run generated scripts or compiler fixtures need an executable scratch mount,
for example `--tmpfs /tmp:rw,exec,mode=1777`. A `noexec` mount prevents execution even
when files have executable mode bits.

Filtered Cargo tests run from their crate directory. A test fixture that writes to a relative
`build/` path needs writable scratch space at that location in a read-only container. Prepare the
mount point in the checkout, then overlay it with a tmpfs owned by the test UID. The shared Cargo
target cache does not make crate-local fixture paths writable.

## Recover a live check after an observer timeout

Inspect the exact container before retrying. If it is still running, follow it with
`docker attach --no-stdin --sig-proxy=false`, preserving the original log and saving
continuation output separately. Verify the container exit status and expected artifacts.
The observer timeout alone does not establish the check result.

## Linked worktrees

`docker-local.py` mounts the main checkout’s Git metadata read-only for a linked worktree.
This lets checks read commit history and validate batches. For a `git clone --shared` checkout,
use a normal local clone created with `git clone --no-local` under `build/clones`. The container
cannot read the shared clone’s object alternates.

For direct `docker run` probes, verify the intended checkout with `git -C <checkout> rev-parse
--show-toplevel` and use that absolute root for source mounts. Resolve it once before changing
directories. Create writable output directories under `build/` as the host user before starting
Docker. Use `--mount type=bind,source=…,target=…,readonly` for existing inputs and omit
`readonly` for the prepared output directory.

`--mount` rejects a missing source. The short `-v` form creates a missing host directory
even for a read-only mount, so a wrong relative path can leave root-owned directories inside
a disposable worktree and prevent its removal.

## Run individual check stages

`tests/scripts/rust-check.sh` runs one stage per invocation. Use separate invocations to
verify multiple stages. The dispatcher ignores trailing stage names.

## Quick Start

### Run Tests

```bash
# Build Docker image for testing
docker build -f tools/docker/Dockerfile.dev -t dyapp:dev .

# Run all unit tests
docker run --rm dyapp:dev cargo test --workspace --lib --quiet

# Run integration tests
docker run --rm dyapp:dev cargo test --test integration_tests

# Run all tests with output
docker run --rm dyapp:dev cargo test --workspace --verbose
```

### Build Release Binary

```bash
# Build optimized release binary
docker run --rm -v $(pwd)/build:/app/build dyapp:dev \
  cargo build --release --workspace

# Binaries will be in ./build/release/
```

### Code Quality Checks

```bash
# Format check
docker run --rm dyapp:dev cargo fmt -- --check

# Lint check
docker run --rm dyapp:dev cargo clippy --workspace --all-features -- -D warnings

# Dependency check
docker run --rm dyapp:dev cargo deny check advisories bans licenses sources
```

## Using Docker Compose

### Available Services

```bash
# Run tests (default)
docker compose -f tools/docker/compose.dev.yml -f tests/docker/compose.dev.yml --profile test run --rm dev

# Build release binary
docker compose -f tools/docker/compose.dev.yml --profile build run --rm build

# Quality checks
docker compose -f tools/docker/compose.dev.yml -f tests/docker/compose.dev.yml --profile quality run --rm quality

# Code coverage
docker compose -f tools/docker/compose.dev.yml -f tests/docker/compose.dev.yml --profile coverage run --rm coverage

# Security checks
docker compose -f tools/docker/compose.dev.yml -f tests/docker/compose.dev.yml --profile security run --rm security
```

## Project test and quality commands

Locally everything runs in Docker through `tools/scripts/` and `tests/scripts/`; nothing needs a host Rust toolchain. CI runs
the same `tests/scripts/rust-check.sh` and `tests/scripts/linux-test.sh` directly on the runner after
`tools/scripts/ci-setup.sh` (Android still uses Docker). Run
`make prepare` once to build the images (it needs network access and is the only target that
pulls anything). Pinned setup downloads preserve curl failures and print the failed public URL
with its exit code; retain that line when investigating provider errors such as HTTP 429.
In a linked worktree, Linux lint and smoke read the shared Git metadata through a read-only mount.
The launcher prepares the nested Tauri mount point before starting the container and writes
generated schemas to `build/linux-tauri-gen`.

| Goal | Command | Runs |
|------|---------|------|
| Unit tests | `make test` | `tests/scripts/docker-test.sh test` |
| Integration | `make test-integration` | bootstrap `integration_tests` + network compose + `rust-check.sh memory` (5-minute RSS plateau) |
| First-deployment rehearsal (about 3 h) | `make rehearsal FROM=<git ref>`, or CI `rehearsal.yml` (manual) | `rust-check.sh rehearsal`: `tests/scripts/rehearsal.py`, see [operator manual](../manuals/bootstrap.md#first-deployment) |
| Everything (pre-push) | `make test-all` | `tests/scripts/docker-test.sh all` |
| Debian 12 package | `make deb` | `tools/scripts/build-deb.sh` (.deb and tar.gz for `dyappd` and the desktop client), then `tests/scripts/deb-test.sh`, `tests/scripts/tarball-test.sh` and `tests/scripts/client-deb-test.sh` on bookworm-slim with procps and systemd (`tests/docker/Dockerfile.deb-test`; `deb-test.sh` runs `systemd-analyze verify` on the unit) |
| Container image | `make image` | builds `dyappd:latest` (`tools/docker/Dockerfile.dyappd`), with Debian hardening flags and AWS-LC's own per-file optimization levels, then `tests/scripts/image-test.sh`, which waits for an `Info` response and reads the full container log when checking for a listener record |
| fmt check | `make fmt` | root workspace and native desktop crates; `make fmt-write` applies formatting in Docker |
| Fast static checks | `make quick-check` | Rust formatting, Biome lint/format, SwiftLint/swift-format, Kotlin lint/format, Protobuf lint/format and Python lint in Docker; no compilation |
| Lint / quality (pre-commit) | `make quality` (= `lint`, `check`) | `tests/scripts/check-quality.sh` |
| Python lint only | `make lint-python` | Ruff format check, flake8 with complexity 10, strict mypy for every source/local stub and exact `noqa` validation in Docker |
| Python formatting | `make fmt-python` | pinned Ruff writes all Python under `tests/` and `tools/` in Docker |
| Kotlin formatting | `make fmt-kotlin` | pinned detekt-formatting corrects all owned Android Kotlin sources in Docker and checks the result |
| Android lint only (seconds) | `make lint-android` | `tests/scripts/rust-check.sh android-lint`: `check-repository.py` and detekt, both run; nothing compiles, so after a UniFFI record gains a field grep its constructors in `src/test` and `src/androidTest` too |
| Coverage ratchet (lines, tests/scripts/baselines.toml) | `make coverage` | `tests/scripts/docker-test.sh coverage` |
| Security | `make security` (= `audit`, `deny`) | `tests/scripts/docker-test.sh security` |
| MSRV / type check | `make msrv` | `cargo check --workspace --all-features --all-targets` |
| Rust public API audit | `make lint-rust-api` | Hawk in Docker; compiles the root workspace, included in `make quality` |
| Rust API docs | `make doc` | output stays in the Docker volume, see [documentation.md](../development/documentation.md) |
| UI tests | `make ui-test`, `ui-test-android`, `ui-test-android-emulator`, `ui-test-linux` | see [ui-testing.md](../testing/ui-testing.md) |

Android's shared text components in `Page.kt` are `PageTitle` for a page and `CardTitle` for a
semantic group heading. Kotlin lint does not compile callers: it cannot prove that a helper name or
generated FFI member exists; the Android/CodeQL compilation jobs supply that evidence.

Hawk includes test and other non-production consumers. New regression tests can make an old
`hawk::dead_public` expectation stale; remove the stale marker instead of relaxing the audit.
On failure, inspect only the `diagnostics` list in the container's `build/unused-public.json`.
Its production roots in `hawk.toml` exclude the standalone desktop workspaces. A core wrapper used
only by desktop can therefore look unused: reuse an existing shared entry point when sufficient,
and do not introduce a new dead-public exception merely to expose a thin representation adapter.

`make msrv` covers only the root Cargo workspace; it does not compile the separate
`clients/linux`, `clients/windows` and `clients/macos` test binaries. Their native CI jobs cover them.
For direct filtered Cargo tests in a read-only container, remember that test processes run from
each crate directory. Relative `build/` fixtures need writable per-crate scratch mounts; create
the empty host mountpoint before overlaying it with a UID-1000 tmpfs. The root target cache alone
does not make these fixture paths writable.
A gated protocol responder must keep polling its swarm while awaiting release, so identify and
probe traffic remains live. Finish auxiliary probe handshakes before holding a production request;
then use the request signal to gate only the transition under review.
Verify [filtered Rust test results](../testing/README.md#deterministic-tests).
Do not delete caches or restart live checks to recover output.
The Linux and Android UI services build the current checkout, mounted read-only; only a changed
Dockerfile needs `make prepare`. The Android build (`android-build`) is online and fetches its
Gradle and cargo dependencies into `build/android-build`.

There are no other targets (no `ui-test-all`, no npm). Details: [testing](../testing/README.md),
[Docker](../testing/docker.md), [CI](../development/ci-matrix.md).

See [Docker checks in linked worktrees](../testing/docker.md#linked-worktrees).

Rust tests run with the crate directory as their working directory. Repository-local test
artifacts must derive the root `build/` path from `CARGO_MANIFEST_DIR`; `current_dir()/build`
creates unignored fixture files under the crate and can break repository source checks.
Store media lives in the database's parent directory: random database filenames alone do not
isolate identity-local packs or originals. Give each test identity its own directory.

## Using the Helper Script

The dev and test containers mount the checkout's `build/workspace` at `/workspace/build`.
Compiler reports under `build/complexity/` and `build/check-output/` inside the container
remain available in that checkout after the container exits.

`docker-local.py` keeps the first 64 KiB and last 256 KiB of each stage in memory.
Full logs go to `DYAPP_CHECK_LOG_DIR` (default `build/check-output`). Pass
`--log-file PATH` as the first argument to append the full output to a chosen file.

Prefer `make test`, `make quality` and `make test-all` (or the equivalent helper commands
below). Each captured Docker stage prints one `OK` line, or `FAIL`/`FIX`/`DETAILS`
with selected diagnostics and a retained raw-log pointer.
Set `DYAPP_VERBOSE=1` for live output; without it a passing run prints only its `OK`
line, not the command's own output (test names, counts). Runs take a host-wide lock
(`dyapp-docker.lock` in the temp directory), so a second run waits until a long one,
such as a mutation run, finishes. Interactive shells stream automatically.

```bash
./tests/scripts/docker-test.sh --help
```

### Available Commands

```bash
# Run tests
./tests/scripts/docker-test.sh test

# Build release binary
make build

# Quality checks
./tests/scripts/docker-test.sh quality

# Code coverage
./tests/scripts/docker-test.sh coverage

# Security checks
./tests/scripts/docker-test.sh security

# Run all checks
./tests/scripts/docker-test.sh all

# Interactive shell
./tests/scripts/docker-test.sh shell

```

## Examples

### Example 1: Run Tests Only

```bash
$ docker run --rm dyapp:dev cargo test --workspace --lib

running 78 tests
...
test result: ok. 78 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

### Example 2: Run Specific Crate Tests

```bash
# Test only messaging crate
docker run --rm dyapp:dev cargo test -p dyapp-messaging

# Test only video crate
docker run --rm dyapp:dev cargo test -p dyapp-video
```

### Example 3: Run Tests with Output

```bash
# Show test output (useful for debugging)
docker run --rm dyapp:dev \
  cargo test --workspace --lib -- --nocapture
```

### Example 4: Code Coverage

```bash
# Generate coverage report and apply the line coverage ratchet (cargo-llvm-cov)
bash tests/scripts/docker-test.sh coverage   # or: make coverage
```

## Volume Mounts

Share files between host and container:

```bash
# Mount current directory (read-only)
docker run --rm -v $(pwd):/app:ro dyapp:dev cargo test

# Mount target directory for caching builds
docker run --rm -v $(pwd)/build:/app/build dyapp:dev cargo build --release

# Mount for development (read-write)
docker run --rm -v $(pwd):/app dyapp:dev bash
# Now edit files in /app/src/* and they reflect on host
```

## Environment Variables

```bash
# Set Rust log level
docker run --rm -e RUST_LOG=debug dyapp:dev cargo test

# Set backtrace
docker run --rm -e RUST_BACKTRACE=1 dyapp:dev cargo test

# Disable incremental compilation (faster in containers)
docker run --rm -e CARGO_INCREMENTAL=0 dyapp:dev cargo build
```

## Performance Tips

### Use BuildKit for Faster Builds

```bash
# Enable Docker BuildKit (faster layer caching)
DOCKER_BUILDKIT=1 docker build -f tools/docker/Dockerfile.dev -t dyapp:dev .
```

### Gradle distribution downloads

Android image preparation uses the pinned Gradle wrapper with a 60-second network timeout and
three retries with backoff for transient download failures. Distribution URL validation and the
pinned SHA-256 remain mandatory; exhausted retries fail the image build.

### Build output

The crates are fetched into the images. If Docker's DNS fails during image preparation, run
`DYAPP_BUILD_NETWORK=host make prepare`; this changes only build networking, never runtime isolation.
Containers run as the host user and write only to
bind-mounted directories under `build/` (`workspace`, `linux`, `*-reports`, `android-build`,
`android-avd`), so `rm -rf build/workspace` clears the Rust build cache and
`rm -rf build/android-build` the Android build, Gradle and cargo caches. The `workspace` bind mount
also keeps compiler and complexity diagnostics readable in the same checkout or linked worktree.
When the launcher pre-creates bind directories from Compose files, it recognizes literal
`build/` paths and default paths inside Compose variable expressions.
Offline Rust checks use the Git dependencies fetched into the prepared image. An empty host
cache would hide those dependencies. Set `DYAPP_CARGO_GIT_CACHE` to an existing populated directory
to explicitly mount it with the Docker launcher. For a linked worktree, the launcher mounts the main
checkout's Git metadata read-only at the path referenced by `.git`. Standard Make targets need no
manual Compose override.

Local Docker test and quality runs share Rust compiler results through `sccache`. The launcher
starts a Valkey cache for the main checkout and its linked worktrees. It listens only on a
Unix socket under the main checkout's `build/rust-cache` and keeps up to 2 GB of cache entries
in memory. Each worktree keeps its own Cargo target directory under `build/workspace`.
Local `make quality` runs from the same checkout and its linked worktrees wait for a shared
lock under the primary checkout's `build/tmp`. Only one quality run fills the cache at a time.
Set `DYAPP_RUST_CACHE=0` to run a local check without the compiler cache.
Rebuild the dev image with `make prepare` when switching to this launcher from an older image.

### Use `--rm` Flag

Always use `--rm` to automatically remove container after exit:

```bash
# Good - container removed after test
docker run --rm dyapp:dev cargo test

# Bad - leaves container behind
docker run dyapp:dev cargo test
# Remember to clean up: docker ps -a | grep dyapp
```

## Container isolation

`check-container-isolation.sh` requires a non-root runtime, writable `HOME`, zero
effective capabilities, no-new-privileges and no host Docker/X11 sockets. It
prints `OK container-isolation` or a self-contained `FAIL`/`FIX`/`DETAILS` block;
its fix pointer is checked against the central map. `--raw` includes the previous
UID/capability metadata after enforcing the same predicates. Keep the configured
isolation when fixing a failure; do not grant capabilities or mount control
sockets to make the check pass.

Keep writable runtime mounts outside read-only source or artifact binds. Docker cannot create a
missing child mountpoint inside a read-only parent bind; the container fails before its entrypoint
runs. The native Android visual runner therefore writes ADB diagnostics to `/visual-runtime`,
independently of the read-only `/app/build` APK artifacts.

## Troubleshooting

Quiet remote-cache image builds recover once from the exact BuildKit `ERROR: blob sha256:…: not found`
diagnostic, after the first build process exits. The recovery omits cache import and adds
`--no-cache`; build arguments, context, environment and permitted cache export stay unchanged.
Both raw logs are retained and an `INFO` line identifies the first failure. A compiler/configuration
error, interruption or second failure remains fatal. Verbose streaming builds retain their direct
behavior. Recovery deletes no cache or application data and uses no delay-based retry.

The network-test image builds the current Rust tree in a fresh `/build-src` directory while
writing binaries to `/workspace/build`. This prevents renamed binary targets left in the
prepared base image from appearing alongside current sources during Cargo discovery. The fresh
tree includes `vendor`, so Cargo can resolve the checked-in connection-limits path patch.
If the compiler suggests an API that no longer exists although the mounted source is current, the
shared Cargo cache can predate a renamed symbol; run `cargo clean -p <crate>` for the stale
dependency before retrying. The loopback and Compose network fixtures explicitly set `search.min_profile_pow_bits = 0`
because the test client's `sign-profile` command emits zero-difficulty records. Production
nodes retain the default threshold of 11 bits. The real-TCP protocol tests additionally
exercise nonzero proof thresholds on store-only and mixed-role nodes, including replica admission,
confirmed-proof caching, rejected forgeries and connection survival after rate limiting.

Quiet stage failures, shell aggregates, the operator image test and build
preflight failures use `FAIL`/`FIX`/`DETAILS`. Shell aggregates accept `--raw`
to bypass their frontend; help and interactive/verbose modes remain direct.
The image test preserves its original failure over a later temporary-volume
cleanup failure, and a cleanup failure still fails an otherwise successful run.
The raw-log pointer retains unrecognized messages as well as full recognized
errors. Gradle failures select the failed task/dependency block and compiler
errors, omitting passing tasks and generic retry advice. Check Docker daemon
access and the named Compose file/service before retrying. Unsupported build options/configuration fail before image builds so
CPU limits cannot be bypassed. Malformed Compose JSON, missing commands and
startup errors also fail with this contract. Successful configuration JSON is
an internal data value and is not printed as passing progress.

Rust `build`, `test`, `cov-build`, `cov-test`, `cov-report`, `coverage`,
`network` and `memory` stages use the shared runner. Quality/security retain
one result per mapped tool. Make targets `fmt`, `msrv`, `doc` and the explicit
integration-test Cargo command also use mapped runners inside Docker, so a
failed assertion or compiler error keeps its diagnostic context. Config JSON
and coverage JSON/LCOV/text remain data artifacts; interactive shells and
explicit verbose output remain streaming modes. Platform/UI/package/release
entry points are a separate staged rollout, not covered by this inventory.

### Issue: "No such file or directory"

```text
error: could not find `Cargo.toml`
```

**Fix:** Run from project root:

```bash
cd dyapp/
docker run --rm dyapp:dev cargo test
```

### Issue: "cargo not found"

```text
/bin/bash: cargo: command not found
```

**Fix:** Make sure Docker image was built:

```bash
docker build -f tools/docker/Dockerfile.dev -t dyapp:dev .
```

### Issue: Tests timeout

```text
error: could not compile `dyapp`
thread 'main' panicked at 'operation timed out'
```

**Fix:** Increase timeout:

```bash
docker run --rm dyapp:dev cargo test --workspace --release
```

### Issue: Out of disk space

```text
no space left on device
```

**Fix:** Clean up Docker:

```bash
docker system prune -a
docker volume prune
```

### Issue: Permission denied on volume mount

```text
error: Permission denied
```

Check the bind source and the UID of the container process. For a missing source or
unexpected root-owned directory, follow [Linked worktrees](#linked-worktrees).
For writable output, use a host-owned directory and run the check with the host UID and GID.

## Dockerfile Customization

### Add More Tools

Edit `tools/docker/Dockerfile.dev` to install additional tools:

```dockerfile
RUN apt-get update && apt-get install -y \
    build-essential \
    pkg-config \
    git \
    curl \
    && rm -rf /var/lib/apt/lists/*

# Install Rust tools
RUN cargo install --locked cargo-machete   # example extra tool
```

### Production image

`make image-build` builds the operator image `dyappd:latest` from
[Dockerfile.dyappd](../../tools/docker/Dockerfile.dyappd). The
[packaging workflow](../development/build.md#local-build-and-packaging) produces the release
image. The [operator manual](../manuals/bootstrap.md#getting-dyappd) explains how to verify the
image published to GHCR before installation.

## CI/CD Integration

### GitHub Actions

```yaml
name: Docker Tests

on: [push, pull_request]

jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: docker/setup-buildx-action@v2
      - uses: docker/build-push-action@v4
        with:
          file: ./tools/docker/Dockerfile.dev
          tags: dyapp:ci
          load: true
      - run: docker run --rm dyapp:ci cargo test --workspace
```

### GitLab CI

```yaml
test:
  image: rust:latest
  script:
    - cargo test --workspace --lib --quiet
  cache:
    paths:
      - build/
```

## References

- [Docker Official Rust Image](https://hub.docker.com/_/rust)
- [Docker CLI Reference](https://docs.docker.com/engine/reference/commandline/docker/)
- [Docker Compose Reference](https://docs.docker.com/compose/)
- [BuildKit Documentation](https://docs.docker.com/build/buildkit/)
