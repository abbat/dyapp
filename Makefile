.PHONY: help install prepare test test-integration test-all coverage coverage-check mutants fuzz quality lint check quick-check lint-android lint-linux lint-rust-api lint-web fmt-web lint-swift fmt-swift fmt fmt-write build release deb deb-prepare deb-build deb-build-prepare image image-build security audit deny msrv doc rehearsal pre-commit pre-push ui-test ui-test-android ui-test-android-emulator ui-test-linux ui-prototype ui-prototype-android ui-test-shell

.SILENT:

DOCKER = python3 tools/scripts/docker-local.py
TEST_FILES = -f tools/docker/compose.dev.yml -f tests/docker/compose.dev.yml
TEST_COMPOSE = $(DOCKER) $(TEST_FILES)
DEV_RUN = --profile test run --no-deps --pull never dev
DEV = $(DOCKER) --disposable-check-output $(TEST_FILES) $(DEV_RUN)
CHECK_CMD = python3 -B tools/scripts/run-check.py --log-dir build/check-output
CHECK = $(DEV) $(CHECK_CMD)

help:
	@echo "prepare | test | test-integration | test-all | coverage | mutants | fuzz | quality | build | deb | image | ui-test"

install: prepare

prepare:
	bash tests/scripts/docker-test.sh prepare
	$(DOCKER) -f tools/docker/compose.dev.yml --profile base build linux-base
	bash tests/scripts/ui-test.sh prepare
	bash tests/scripts/docker-test.sh network-prepare
	$(MAKE) deb-prepare

deb-build-prepare:
	$(DOCKER) -f tools/docker/compose.dev.yml --profile deb build deb

deb-prepare: deb-build-prepare
	$(TEST_COMPOSE) --profile deb build deb-test
	docker compose -f tools/docker/compose.dev.yml -f tests/docker/compose.dev.yml --profile deb pull tarball-test client-deb-test

test:
	bash tests/scripts/docker-test.sh test

test-integration:
	$(TEST_COMPOSE) $(DEV_RUN) $(CHECK_CMD) rust-test -- cargo test -p dyapp-bootstrap --test integration_tests --all-features --locked --offline
	bash tests/scripts/docker-test.sh network
	$(DEV) bash tests/scripts/rust-check.sh memory

# First-deployment rehearsal with production defaults, upgrading from FROM (a git ref); ~3 h.
rehearsal:
	$(DEV) env REHEARSAL_FROM=$(FROM) bash tests/scripts/rust-check.sh rehearsal

test-all:
	bash tests/scripts/docker-test.sh all

coverage coverage-check:
	bash tests/scripts/docker-test.sh coverage

# Practice B2: every mutant in Rust code changed since origin/main is caught.
mutants:
	$(DEV) bash tests/scripts/rust-check.sh mutants

# Practice B4: every fuzz target for FUZZ_SECONDS (default 60).
fuzz:
	$(DEV) env FUZZ_SECONDS=$${FUZZ_SECONDS:-60} bash tests/scripts/rust-check.sh fuzz

# Static checks only: no Cargo build, Clippy compilation or native UI tests.
quick-check: fmt lint-web lint-swift lint-proto lint-python lint-android

quality lint check:
	bash tests/scripts/check-quality.sh

.PHONY: lint-proto fmt-proto lint-python fmt-python fmt-kotlin

lint-python:
	$(DEV) bash tests/scripts/rust-check.sh python-check

fmt-kotlin:
	$(TEST_COMPOSE) -f tools/docker/compose.format.yml --profile test run --no-deps --pull never dev bash tests/scripts/rust-check.sh kotlin-format

fmt-python:
	$(TEST_COMPOSE) -f tools/docker/compose.format.yml --profile test run --no-deps --pull never dev bash tests/scripts/rust-check.sh python-format

lint-proto:
	$(DEV) bash tests/scripts/rust-check.sh proto-check

fmt-proto:
	$(TEST_COMPOSE) -f tools/docker/compose.format.yml --profile test run --no-deps --pull never dev bash tests/scripts/rust-check.sh proto-format

lint-swift:
	$(DEV) bash tests/scripts/rust-check.sh swift-check

fmt-swift:
	$(TEST_COMPOSE) -f tools/docker/compose.format.yml --profile test run --no-deps --pull never dev bash tests/scripts/swift-format.sh format
	$(TEST_COMPOSE) -f tools/docker/compose.format.yml --profile test run --no-deps --pull never dev swiftlint --fix --quiet --no-cache clients/ios

lint-web:
	$(DEV) bash tests/scripts/rust-check.sh web-check

fmt-web:
	$(TEST_COMPOSE) -f tools/docker/compose.format.yml --profile test run --no-deps --pull never dev bash tests/scripts/rust-check.sh web-format

fmt:
	$(DEV) bash tests/scripts/rust-check.sh fmt

# Formatting is the only operation that needs a writable source mount.
fmt-write:
	$(TEST_COMPOSE) -f tools/docker/compose.format.yml --profile test run --no-deps --pull never dev bash tests/scripts/rust-check.sh fmt-write

build release:
	python3 tools/scripts/run-check.py --log-dir build/check-output rust-build -- $(DOCKER) -f tools/docker/compose.dev.yml --profile build run --no-deps --pull never build

# build/deb/dyappd_<version>_<arch>.deb and dyappd-<version>-<machine>-linux-gnu.tar.gz, then a
# test install of each on a clean Debian 12; the same pair for the desktop client (dyapp_...,
# dyapp-...), installed with apt and smoke-tested under Xvfb.
deb-build:
	mkdir -p build/deb
	DYAPP_UID=$$(id -u) DYAPP_GID=$$(id -g) $(DOCKER) -f tools/docker/compose.dev.yml --profile deb run --rm --no-deps --pull never deb

deb: deb-build
	$(TEST_COMPOSE) --profile deb run --rm --no-deps --pull never deb-test
	$(TEST_COMPOSE) --profile deb run --rm --no-deps --pull never tarball-test
	$(TEST_COMPOSE) --profile deb run --rm --no-deps --pull never client-deb-test

# dyappd:latest, then a run with a read-only root, no capabilities and one volume.
image-build:
	$(DOCKER) -f tools/docker/compose.dev.yml --profile image build dyappd

image: image-build
	bash tests/scripts/image-test.sh

security audit deny:
	bash tests/scripts/docker-test.sh security

msrv:
	$(CHECK) rust-build -- cargo check --workspace --all-features --all-targets --locked --offline

doc:
	$(TEST_COMPOSE) $(DEV_RUN) bash tests/scripts/rust-check.sh rustdoc

lint-android:
	bash tests/scripts/docker-test.sh lint-android

pre-commit: quality

pre-push: test-all

ui-test:
	bash tests/scripts/ui-test.sh all

ui-test-android:
	bash tests/scripts/ui-test.sh android

ui-test-android-emulator:
	bash tests/scripts/ui-test.sh android-emulator

ui-prototype:
	bash tests/scripts/ui-test.sh prototype

ui-prototype-android:
	bash tests/scripts/ui-test.sh prototype-android

lint-rust-api:
	$(DEV) bash tests/scripts/rust-check.sh unused-public

lint-linux:
	$(DOCKER) -f tests/docker/compose.ui.yml --profile linux run --no-deps --pull never linux-test bash tests/scripts/linux-test.sh --raw --lint

ui-test-linux:
	bash tests/scripts/ui-test.sh linux

ui-test-shell:
	bash tests/scripts/ui-test.sh shell android
