"""Verify CI tool setup, workflow routing and build evidence."""

from __future__ import annotations

import hashlib
import importlib.util
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import time
import tomllib
import typing
import unittest
from unittest.mock import patch

import yaml

ROOT = Path(__file__).resolve().parents[1]
UBUNTU_SOURCES = "/etc/apt/sources.list.d/ubuntu.sources"
STUB = """#!/usr/bin/env python3
import json
import os
from pathlib import Path
import sys
name = Path(sys.argv[0]).name
with open(os.environ["DYAPP_SETUP_COMMAND_LOG"], "a") as stream:
    stream.write(json.dumps([name, *sys.argv[1:]]) + "\\n")
if name == "curl" and os.environ.get("DYAPP_SETUP_INVALID_ACTIONLINT"):
    output = Path(sys.argv[sys.argv.index("-o") + 1])
    output.write_bytes(b"invalid archive")
    sys.exit(0)
if name in ("docker", "curl"):
    sys.exit(94)
if name == "sudo" and sys.argv[1] != "apt-get":
    sys.exit(95)
"""


DRAFT_UPDATE_GROUP_SUFFIX = (
    "${{ github.event_name == 'pull_request' && "
    "github.event.pull_request.draft && "
    "github.event.action != 'converted_to_draft' && '-draft' || '' }}"
)


sys.path.insert(0, str(ROOT / "tools/scripts"))
if typing.TYPE_CHECKING:
    import fixture_contracts as fc


class DockerCheckLifecycle(unittest.TestCase):
    def test_disposable_checks_retain_only_run_reports(self) -> None:
        spec = importlib.util.spec_from_file_location(
            "docker_local", ROOT / "tools/scripts/docker-local.py"
        )
        assert spec is not None and spec.loader is not None
        runner = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(runner)
        for exit_code, stop_code, expected in (
            (0, 0, 0),
            (23, 0, 23),
            (130, 0, 130),
            (23, 19, 23),
        ):
            with self.subTest(exit_code=exit_code, stop_code=stop_code):
                with tempfile.TemporaryDirectory() as directory:
                    root = Path(directory)
                    scratch, reports = runner.check_directories(root)
                    concurrent, _ = runner.check_directories(root)
                    persistent = root / "build/workspace"
                    persistent.mkdir()
                    (scratch / "batches.json").write_text("report")
                    (scratch / "debug").mkdir()

                    def execute(
                        command: "typing.Sequence[str]",
                        **kwargs: typing.Unpack[fc.ProcessOptions],
                    ) -> "subprocess.CompletedProcess[bytes]":
                        self.assertTrue(scratch.is_dir())
                        if command == ["run"] and exit_code == 130:
                            raise KeyboardInterrupt
                        status = exit_code if command == ["run"] else stop_code
                        return subprocess.CompletedProcess(command, status)

                    with (
                        patch.object(
                            runner.subprocess, "run", side_effect=execute
                        ),
                        patch.object(runner.sys, "stdout", io.StringIO()),
                        patch.object(runner.sys, "stderr", io.StringIO()),
                    ):
                        status = runner.run_logged(
                            ["run"],
                            {"DYAPP_VERBOSE": "1"},
                            "stage",
                            ["stop"],
                            after_stop=lambda: runner.retain_check_output(
                                scratch, reports
                            ),
                        )
                    self.assertEqual(status, expected)
                    self.assertEqual(scratch.is_dir(), bool(stop_code))
                    if not stop_code:
                        self.assertEqual(
                            (reports / "batches.json").read_text(), "report"
                        )
                        self.assertFalse((reports / "debug").exists())
                    self.assertTrue(concurrent.is_dir())
                    self.assertTrue(persistent.is_dir())

    def test_local_docker_runs_serialize(self) -> None:
        temporary = ROOT / "build/tmp"
        temporary.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=temporary) as directory:
            docker = Path(directory) / "docker"
            log = Path(directory) / "concurrency"
            docker.write_text(
                "#!/usr/bin/python3\n"
                "import fcntl,os\n"
                'with open("build/tmp/dyapp-docker.lock", "a") as lock:\n'
                " try: fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)\n"
                " except BlockingIOError: pass\n"
                ' else: raise SystemExit("Docker ran without the lock")\n'
                'with open(os.environ["CALL_LOG"], "a") as out:\n'
                ' out.write("locked\\n")\n'
            )
            docker.chmod(0o755)
            environment = {
                **os.environ,
                "PATH": f"{directory}:{os.environ['PATH']}",
                "CALL_LOG": str(log),
            }
            arguments = [
                "python3",
                str(ROOT / "tools/scripts/docker-local.py"),
                "run",
                "dev",
            ]
            with subprocess.Popen(
                arguments, env=environment, cwd=directory
            ) as first:
                try:
                    subprocess.run(
                        arguments,
                        env=environment,
                        cwd=directory,
                        timeout=10,
                        check=True,
                    )
                    self.assertEqual(first.wait(timeout=10), 0)
                finally:
                    if first.poll() is None:
                        first.kill()
            self.assertEqual(log.read_text().splitlines(), ["locked"] * 4)


class CiSetupTest(unittest.TestCase):
    def test_worker_network_probe_retains_the_original_failure(self) -> None:
        scratch = ROOT / "build" / "ci-setup"
        scratch.mkdir(parents=True, exist_ok=True)
        helper = ROOT / "tests/scripts/android-worker-network.sh"
        with tempfile.TemporaryDirectory(dir=scratch) as directory:
            result = subprocess.run(
                [
                    "bash",
                    "-eu",
                    "-c",
                    """
                    source "$1"
                    timeout() {
                        echo 'Network unreachable'
                        return 2
                    }
                    node_action() {
                        echo 'loopback tcp-open' >"$REPORTS/$2-loopback.txt"
                    }
                    peer_phase() {
                        printf '%s\\n' "$*" >>"$REPORTS/phases.txt"
                        return 7
                    }
                    worker_catch_up "$2"
                    """,
                    "test-worker-network",
                    str(helper),
                    directory,
                ],
                cwd=directory,
                env={**os.environ, "REPORTS": directory},
                capture_output=True,
                timeout=5,
                check=False,
            )
            reports = Path(directory)
            self.assertEqual(result.returncode, 7, result.stderr)
            for phase in ("before", "failed"):
                prefix = reports / f"worker-network-{phase}"
                self.assertIn(
                    "guest-route-exit=2",
                    prefix.with_suffix(".txt").read_text(),
                )
                host = reports / (prefix.name + "-loopback.txt")
                self.assertEqual(host.read_text(), "loopback tcp-open\n")
            self.assertEqual(
                (reports / "phases.txt").read_text(),
                "worker catchUpScheduled\n",
            )

    def test_android_link_maps_are_limited_to_android_ffi(self) -> None:
        maps = "/reports/jni-diagnostics"
        wrapper = ROOT / "tools/scripts/android-linker-map.sh"
        for crate, target, instrumented in (
            ("dyapp_ffi", "aarch64-linux-android", True),
            ("dyapp_ffi", "x86_64-linux-android", True),
            ("dyapp_ffi", "x86_64-unknown-linux-gnu", False),
            ("dependency", "aarch64-linux-android", False),
        ):
            with self.subTest(crate=crate, target=target):
                arguments = ["--crate-name", crate, "--target", target]
                output = subprocess.check_output(
                    [str(wrapper), "/bin/echo", *arguments],
                    env={"DYAPP_ANDROID_LINK_MAPS": maps},
                    text=True,
                )
                expected = " ".join(arguments)
                if instrumented:
                    expected += f" -C link-arg=-Wl,-Map,{maps}/{target}.map"
                self.assertEqual(output.strip(), expected)

    def test_android_link_evidence_records_staged_jni(self) -> None:
        script = ROOT / "tests/scripts/android_reproducible_container.py"
        spec = importlib.util.spec_from_file_location("android_pair", script)
        assert spec is not None and spec.loader is not None
        producer = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(producer)
        with tempfile.TemporaryDirectory(dir=ROOT / "build") as temporary:
            root = Path(temporary)
            reports = root / "reports"
            maps = reports / "jni-diagnostics"
            maps.mkdir(parents=True)
            jni = root / "build/android/app/rust/release/jniLibs"
            for abi, target in (
                ("arm64-v8a", "aarch64-linux-android"),
                ("x86_64", "x86_64-linux-android"),
            ):
                (maps / f"{target}.map").write_text(".gcc_except_table")
                (jni / abi).mkdir(parents=True)
                (jni / abi / "libdyapp_ffi.so").write_bytes(b"abc")
            producer.retain_jni_evidence(root, reports)
            evidence = json.loads(
                (maps / "jni-before-packaging.json").read_text()
            )
            checksum = hashlib.sha256(b"abc").hexdigest()
            self.assertEqual(
                evidence, {"arm64-v8a": checksum, "x86_64": checksum}
            )

    def test_linux_release_input_inventory(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        verifier = ROOT / "tests/scripts/verify-linux-release-inputs.sh"
        deb = "dyapp_0.0.2_amd64.deb"
        archive = "dyapp-0.0.2-x86_64-linux-gnu.tar.gz"
        for scenario in (
            "exact",
            "version",
            "substituted",
            "missing",
            "extra",
        ):
            with (
                self.subTest(scenario=scenario),
                tempfile.TemporaryDirectory(dir=build) as temporary,
            ):
                directory = Path(temporary)
                (directory / deb).write_bytes(b"package")
                (directory / archive).write_bytes(b"archive")
                manifest = subprocess.check_output(
                    ["sha256sum", "--", deb, archive], cwd=directory
                )
                (directory / "SHA256SUMS").write_bytes(manifest)
                if scenario == "substituted":
                    (directory / archive).write_bytes(b"other")
                if scenario == "missing":
                    (directory / archive).unlink()
                if scenario == "extra":
                    (directory / "extra.deb").write_bytes(b"duplicate")
                version = "0.0.3" if scenario == "version" else "0.0.2"
                result = subprocess.run(
                    ["bash", str(verifier), temporary, version],
                    capture_output=True,
                    check=False,
                )
                self.assertEqual(
                    result.returncode == 0,
                    scenario == "exact",
                    result.stderr,
                )

    def test_readme_capture_keeps_its_summary_and_producer_lanes(self) -> None:
        workflow = ROOT / ".github/workflows/ci.yml"
        jobs = yaml.safe_load(workflow.read_text())["jobs"]
        for lane in ("docker", "linux"):
            with self.subTest(lane=lane):
                self.assertIn("== 'readme-capture'", jobs[lane]["if"])
        self.assertIn("!= 'readme-capture'", jobs["core"]["if"])
        self.assertEqual(jobs["docker-emulators"]["needs"], "docker")
        self.assertIn("!inputs.readme_capture", jobs["docker-emulators"]["if"])
        for lane in ("apple-macos", "ios-build", "windows"):
            with self.subTest(lane=lane):
                self.assertNotIn("readme-capture", jobs[lane]["if"])
        self.assertIn("inputs.readme_capture", jobs["summary"]["name"])
        summary_name = jobs["summary"]["name"]
        self.assertIn("'README capture' || 'required'", summary_name)

    def test_pull_request_jobs_follow_draft_transitions(self) -> None:
        roots = {
            "batch-policy": "batches",
            "ci": "plan",
            "codeql": "plan",
            "linux-package-acceptance": "package",
            "pr-guard": "guard",
            "python-lint": "plan",
            "security": "plan",
        }
        active_pr = "github.event.pull_request.draft == false"
        gate = f"github.event_name != 'pull_request' || {active_pr}"
        for workflow, root in roots.items():
            with self.subTest(workflow=workflow):
                path = ROOT / ".github" / "workflows" / f"{workflow}.yml"
                raw = yaml.safe_load(path.read_text())
                events = raw[True]  # PyYAML reads the workflow key on as bool.
                self.assertEqual(
                    set(events["pull_request"]["types"]),
                    {
                        "opened",
                        "synchronize",
                        "reopened",
                        "ready_for_review",
                        "converted_to_draft",
                    },
                )
                jobs = raw["jobs"]
                auxiliary = {"codeql", "python-lint", "security"}
                expected = active_pr if root == "guard" else gate
                if workflow in auxiliary:
                    expected = f"({gate}) && (github.event_name != 'push' || "
                    expected += "github.ref == 'refs/heads/main' || "
                    expected += "github.ref_type == 'tag')"
                self.assertEqual(jobs[root]["if"], expected)
                for name, job in jobs.items():
                    if name != root and name != "review-dates":
                        self.assertIn("needs", job)
                    elif name == "review-dates":
                        self.assertEqual(
                            job["if"], "github.event_name == 'schedule'"
                        )
                group = raw["concurrency"]["group"]
                self.assertIn("github.ref", group)
                self.assertTrue(group.endswith(DRAFT_UPDATE_GROUP_SUFFIX))
                self.assertIn(
                    raw["concurrency"]["cancel-in-progress"],
                    (True, "${{ github.event_name == 'pull_request' }}"),
                )
                if workflow == "ci":
                    self.assertIn("workflow_dispatch", events)
                    self.assertEqual(
                        jobs["summary"]["if"], f"always() && ({gate})"
                    )
                if workflow in auxiliary:
                    self.assertIn("push", events)
                    for job in jobs.values():
                        if job.get("needs") == root:
                            self.assertIn(
                                "needs.plan.result == 'success'", job["if"]
                            )

    def test_gradle_verification_binds_source_and_isolates_cache(self) -> None:
        workflow = yaml.safe_load(
            (ROOT / ".github/workflows/gradle-verification.yml").read_text()
        )
        self.assertEqual(workflow["permissions"], {"contents": "read"})
        tooling_job = workflow["jobs"]["tooling"]
        self.assertEqual(tooling_job["if"], "github.ref == 'refs/heads/main'")
        job = workflow["jobs"]["generate"]
        self.assertEqual(job["needs"], "tooling")
        steps = {step["name"]: step for step in job["steps"] if "name" in step}
        validate = steps["validate reviewed SHA"]
        for source, accepted in (
            ("a" * 40, True),
            ("a" * 39, False),
            ("dependabot/gradle/candidate", False),
            ("refs/heads/main", False),
        ):
            with self.subTest(source=source):
                process = subprocess.run(
                    ["bash", "-c", validate["run"]],
                    env=dict(os.environ, REVIEWED_SHA=source),
                    capture_output=True,
                    check=False,
                )
                self.assertEqual(process.returncode, 0 if accepted else 1)

        names = list(steps)
        self.assertLess(
            names.index("verify and load trusted image"),
            names.index("fetch reviewed source"),
        )
        tooling = steps["checkout trusted tooling"]["with"]
        self.assertEqual(tooling["ref"], "${{ github.sha }}")
        self.assertFalse(tooling["persist-credentials"])
        tooling_steps = {
            step["name"]: step
            for step in tooling_job["steps"]
            if "name" in step
        }
        prepare = tooling_steps["prepare existing Android toolchain"]["run"]
        self.assertNotIn("cache", str(job))
        self.assertNotIn("fetch reviewed source", tooling_steps)
        fetch = steps["fetch reviewed source"]
        self.assertEqual(fetch["env"], validate["env"])
        self.assertIn('git archive "$REVIEWED_SHA"', fetch["run"])
        self.assertIn(
            '"$(git rev-parse FETCH_HEAD)" == "$REVIEWED_SHA"', fetch["run"]
        )
        load = steps["verify and load trusted image"]["run"]
        self.assertLess(
            load.index("sha256sum --check"), load.index("docker load")
        )
        self.assertIn("--cache-from type=gha", prepare)
        self.assertNotIn("--cache-to", prepare)

        generate = steps["generate candidate"]
        self.assertEqual(generate["env"], validate["env"])
        run = generate["run"]
        self.assertLess(
            names.index("fetch reviewed source"),
            names.index("generate candidate"),
        )
        self.assertIn(
            "GRADLE_USER_HOME=/app/build/verification-gradle-home", run
        )
        self.assertEqual(run.count('-v "$source_dir:/app"'), 2)
        self.assertEqual(run.count("-v "), 5)
        self.assertNotIn("docker.sock", run)
        self.assertNotIn("--cache-to", run)
        self.assertIn('> "$report_dir/source-head.txt"', run)
        self.assertIn('> "$report_dir/metadata.diff"', run)

    def test_compose_plugin_marker_keeps_both_repository_checksums(self) -> None:
        metadata = ROOT / "clients/android/gradle/verification-metadata.xml"
        text = metadata.read_text()
        marker = text.split(
            'name="org.jetbrains.kotlin.plugin.compose.gradle.plugin"',
            1,
        )[1]
        marker = marker.split("</component>", 1)[0]
        self.assertIn(
            "ee66712b1006e971636f11554af63c56835caf315382ce23e54f59f5b8b9d4f9",
            marker,
        )
        self.assertIn(
            "2fbd59de548dddb09828ed39521bde9ef3c1c05368d70c4be22f335c7c2b6825",
            marker,
        )

    def run_setup(
        self, profile: "str", *, invalid_actionlint: bool = False
    ) -> "tuple[subprocess.CompletedProcess[str], list[list[str]], Path]":
        directory = ROOT / "build/tool-fixtures/ci-setup"
        directory = directory / str(time.time_ns())
        binaries = directory / "bin"
        binaries.mkdir(parents=True)
        for name in ("sudo", "rustup", "curl", "docker"):
            path = binaries / name
            path.write_text(STUB)
            path.chmod(0o755)
        source = directory / "ubuntu.sources"
        source.write_text("Types: deb\n")
        setup = directory / "ci-setup.sh"
        setup.write_text(
            (ROOT / "tools/scripts/ci-setup.sh")
            .read_text()
            .replace(UBUNTU_SOURCES, str(source))
        )
        (directory / "tools/scripts").mkdir(parents=True)
        helper = Path("tools/scripts/fetch-actionlint.sh")
        (directory / helper).write_text((ROOT / helper).read_text())
        log = directory / "commands.jsonl"
        exports = directory / "github-env"
        search_path = str(binaries) + os.pathsep + os.environ["PATH"]
        env = dict(
            os.environ,
            PATH=search_path,
            LC_ALL="C",
            GITHUB_ENV=str(exports),
            DYAPP_SETUP_COMMAND_LOG=str(log),
            TMPDIR=str(directory),
        )
        env.pop("BASH_ENV", None)
        env.pop("DYAPP_SETUP_INVALID_ACTIONLINT", None)
        if invalid_actionlint:
            env["DYAPP_SETUP_INVALID_ACTIONLINT"] = "1"
        result = subprocess.run(
            ["bash", str(setup), profile],
            cwd=directory,
            env=env,
            capture_output=True,
            text=True,
            check=False,
        )
        commands = [json.loads(line) for line in log.read_text().splitlines()]
        return result, commands, exports

    def test_build_profiles_request_only_build_prerequisites(self) -> None:
        channel = tomllib.loads((ROOT / "rust-toolchain.toml").read_text())
        channel = channel["toolchain"]["channel"]
        unrelated = {
            "python3-flake8",
            "shellcheck",
            "xvfb",
            "xauth",
            "dbus-x11",
            "gnome-keyring",
            "libsecret-tools",
        }
        for profile in ("rust-build", "linux-build"):
            with self.subTest(profile=profile):
                result, commands, exports = self.run_setup(profile)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(
                    [row[0] for row in commands], ["sudo", "sudo", "rustup"]
                )
                sources = exports.parent / "ubuntu.sources"
                prefix = [
                    "sudo",
                    "apt-get",
                    "-o",
                    f"Dir::Etc::sourcelist={sources}",
                    "-o",
                    "Dir::Etc::sourceparts=-",
                ]
                self.assertEqual(commands[0], [*prefix, "update", "-q"])
                install = [
                    *prefix,
                    "install",
                    "-y",
                    "-q",
                    "--no-install-recommends",
                ]
                self.assertEqual(commands[1][: len(install)], install)
                packages = set(commands[1][len(install) :])
                self.assertLessEqual(
                    {"build-essential", "pkg-config", "libssl-dev"}, packages
                )
                self.assertFalse(packages & unrelated)
                needed = (
                    "protobuf-compiler"
                    if profile == "rust-build"
                    else "libwebkit2gtk-4.1-dev"
                )
                self.assertIn(needed, packages)
                expected = [
                    "rustup",
                    "toolchain",
                    "install",
                    channel,
                    "--profile",
                    "minimal",
                ]
                self.assertEqual(commands[2], expected)
                self.assertEqual(
                    exports.read_text(), f"RUSTUP_TOOLCHAIN={channel}\n"
                )

    def test_buildkit_fallback_keeps_the_digest_and_bounds_retries(
        self,
    ) -> None:
        directory = ROOT / "build/tool-fixtures/ci-setup" / str(time.time_ns())
        directory.mkdir(parents=True)
        docker = directory / "docker"
        docker.write_text(
            "#!/bin/bash\n"
            'printf "%s\\n" "$*" >> "$PULL_LOG"\n'
            "[[ $1 == pull && $2 == mirror.gcr.io/* && $MIRROR == yes ]]\n"
        )
        docker.chmod(0o755)
        log = directory / "pull.log"
        digest = "sha256:" + "a" * 64
        hub = f"docker.io/moby/buildkit@{digest}"
        mirror = f"mirror.gcr.io/moby/buildkit@{digest}"
        for state, status, pulls in (
            ("yes", 0, [hub, mirror]),
            ("no", 1, [hub, mirror, hub, mirror]),
        ):
            with self.subTest(state=state):
                log.write_text("")
                result = subprocess.run(
                    [
                        "bash",
                        "tools/scripts/pull-pinned-ci-image.sh",
                        "moby/buildkit",
                        digest,
                    ],
                    cwd=ROOT,
                    env=dict(
                        os.environ,
                        PATH=str(directory) + os.pathsep + os.environ["PATH"],
                        PULL_LOG=str(log),
                        MIRROR=state,
                    ),
                    capture_output=True,
                    text=True,
                    check=False,
                    timeout=10,
                )
                self.assertEqual(result.returncode, status, result.stderr)
                self.assertEqual(
                    result.stdout.strip(), mirror if not status else ""
                )
                self.assertEqual(
                    [
                        line[5:]
                        for line in log.read_text().splitlines()
                        if line.startswith("pull ")
                    ],
                    pulls,
                )

    def test_quality_profile_keeps_its_tool_downloads(self) -> None:
        result, commands, _ = self.run_setup("rust")
        self.assertEqual(result.returncode, 1)
        self.assertIn("python3-flake8", commands[1])
        self.assertEqual(
            commands[2][:7],
            [
                "curl",
                "--retry",
                "5",
                "--retry-all-errors",
                "--retry-max-time",
                "120",
                "--max-time",
            ],
        )
        self.assertTrue(
            commands[2][-1].endswith("actionlint_1.7.12_linux_amd64.tar.gz")
        )
        self.assertEqual(len(commands), 3)
        self.assertIn(commands[2][-1], result.stderr)

    def test_actionlint_rejects_bad_bytes_before_installation(self) -> None:
        result, commands, _ = self.run_setup("rust", invalid_actionlint=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("actionlint.tar.gz: FAILED", result.stdout)
        self.assertEqual(
            [row[0] for row in commands], ["sudo", "sudo", "curl"]
        )

    def test_failed_download_names_the_public_url_and_preserves_failure(
        self,
    ) -> None:
        result, commands, _ = self.run_setup("linux")
        self.assertEqual(result.returncode, 94)
        url = "https://registry.npmjs.org/axe-core/-/axe-core-4.14.0.tgz"
        self.assertEqual(commands[-1][:3], ["curl", "--retry", "7"])
        self.assertEqual(commands[-1][-1], url)
        self.assertIn(
            f"Pinned download failed (curl exit 94): {url}", result.stderr
        )
        self.assertFalse(any(row[0] == "rustup" for row in commands))

    def test_fuzz_jobs_use_only_build_prerequisites(self) -> None:
        for name, job in (("fuzz.yml", "build"), ("ci-base.yml", "fuzz")):
            with self.subTest(workflow=name):
                workflow = yaml.safe_load(
                    (ROOT / ".github/workflows" / name).read_text()
                )
                steps = workflow["jobs"][job]["steps"]
                setup = next(
                    step for step in steps if step.get("name") == "setup"
                )
                self.assertEqual(
                    setup["run"], "bash tools/scripts/ci-setup.sh rust-build"
                )
                self.assertTrue(
                    any(
                        step.get("with", {}).get("tool") == "cargo-fuzz@0.13.2"
                        for step in steps
                    )
                )

    def test_nightly_mutants_install_nextest_before_the_baseline(self) -> None:
        workflow = yaml.safe_load(
            (ROOT / ".github/workflows/mutants.yml").read_text()
        )
        steps = workflow["jobs"]["shard"]["steps"]
        baseline = next(
            index
            for index, step in enumerate(steps)
            if step.get("name") == "mutants"
        )
        tools = {
            tool.split("@", 1)[0]
            for step in steps[:baseline]
            for tool in step.get("with", {}).get("tool", "").split(",")
        }
        self.assertLessEqual({"cargo-mutants", "cargo-nextest"}, tools)

    def test_reproducibility_selects_both_build_profiles(self) -> None:
        workflow = yaml.safe_load(
            (ROOT / ".github/workflows/reproducible.yml").read_text()
        )
        matrix = workflow["jobs"]["compare"]["strategy"]["matrix"]["include"]
        self.assertEqual(
            {row["target"]: row["setup"] for row in matrix},
            {"dyappd": "rust-build", "linux": "linux-build"},
        )


class PythonUnusedDefinitions(unittest.TestCase):
    def test_reports_unused_defs_and_keeps_discovered_tests(self) -> None:
        (ROOT / "build").mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=ROOT / "build") as directory:
            root = Path(directory)
            (root / "tools").mkdir()
            (root / "tools/example.py").write_text(
                "def unused_entry():\n    pass\n\n"
                "class UnusedClass:\n    pass\n"
            )
            (root / "tests").mkdir()
            (root / "tests/test_example.py").write_text(
                "from unittest import TestCase, skip\n\n"
                "@skip('fixture')\n"
                "class Collected(TestCase):\n"
                "    def test_case(self):\n"
                "        pass\n"
            )
            check = ROOT / "tests/scripts/check-python-unused.py"
            result = subprocess.run(
                [sys.executable, "-B", str(check)],
                cwd=root,
                capture_output=True,
                text=True,
                check=False,
                timeout=15,
            )
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("unused function 'unused_entry'", result.stdout)
        self.assertIn("unused class 'UnusedClass'", result.stdout)
        self.assertNotIn("Collected", result.stdout)


class ReadmeCapture(unittest.TestCase):
    def test_readme_fixture_runs_only_in_the_explicit_capture_phase(
        self,
    ) -> None:
        primary = (
            ROOT / "tests/scripts/android-test-in-container.sh"
        ).read_text()
        capture = (
            ROOT / "tests/scripts/android-visual-capture.sh"
        ).read_text()
        fixture = "ReadmeVisualTests"
        self.assertIn(f",com.dyapp.{fixture}", primary)
        self.assertIn('-e notClass "$phase_only"', primary)
        self.assertIn(
            f"visual_argument=readmeVisual visual_class={fixture}", capture
        )

    def test_android_showcase_requires_exact_source_and_four_frames(
        self,
    ) -> None:
        Path("build/tmp").mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir="build/tmp") as directory:
            output = Path(directory)
            frames = []
            for screen in ("matched-profile", "chat"):
                for language in ("en", "ru"):
                    name = f"{screen}-{language}-360-light-100-top.png"
                    (output / name).write_bytes(
                        bytes.fromhex(
                            "89504e470d0a1a0a0000000d494844520000016800000280"
                        )
                    )
                    frames.append(
                        {
                            "file": name,
                            "viewport_width_dp": 360,
                            "pixel_width": 360,
                            "pixel_height": 640,
                            "font_percent": 100,
                            "actual_font_scale": 1,
                            "actual_density": 1,
                        }
                    )
            source = "a" * 40
            manifest = {
                "complete": True,
                "source_sha": source,
                "requested_width_dp": 360,
                "frames": frames,
            }
            command = [
                sys.executable,
                "-B",
                str(ROOT / "tests/scripts/android_visual_archive.py"),
                "--kind",
                "readme",
                "--width",
                "360",
                "--source",
                source,
            ]
            for complete, sha, inventory, accepted in (
                (True, source, frames, True),
                (True, "b" * 40, frames, False),
                (False, source, frames, False),
                (True, source, frames[:-1], False),
            ):
                target = output / f"case-{complete}-{sha[0]}-{len(inventory)}"
                manifest.update(
                    complete=complete, source_sha=sha, frames=inventory
                )
                path = output / "manifest.json"
                path.write_text(json.dumps(manifest))
                archive = target.with_suffix(".tar")
                with tarfile.open(archive, "w") as bundle:
                    for member in [path, *output.glob("*.png")]:
                        bundle.add(
                            member,
                            arcname=f"files/readme-visual/360/{member.name}",
                        )
                result = subprocess.run(
                    [
                        *command,
                        "--archive",
                        str(archive),
                        "--output",
                        str(target),
                    ],
                    capture_output=True,
                    text=True,
                    check=False,
                )
                self.assertEqual(
                    result.returncode == 0, accepted, result.stderr
                )


if __name__ == "__main__":
    unittest.main()
