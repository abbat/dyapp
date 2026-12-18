"""Build-only CI setup must not fetch unrelated quality or UI tools."""

from __future__ import annotations

import importlib.util
import io
import json
import os
from pathlib import Path
import subprocess
import sys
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
if name in ("docker", "curl"):
    sys.exit(94)
if name == "sudo" and sys.argv[1] != "apt-get":
    sys.exit(95)
"""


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
    def run_setup(
        self, profile: "str"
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
        log = directory / "commands.jsonl"
        exports = directory / "github-env"
        search_path = str(binaries) + os.pathsep + os.environ["PATH"]
        env = dict(
            os.environ,
            PATH=search_path,
            GITHUB_ENV=str(exports),
            DYAPP_SETUP_COMMAND_LOG=str(log),
            TMPDIR=str(directory),
        )
        env.pop("BASH_ENV", None)
        result = subprocess.run(
            ["bash", str(setup), profile],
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

    def test_quality_profile_keeps_its_tool_downloads(self) -> None:
        result, commands, _ = self.run_setup("rust")
        self.assertEqual(result.returncode, 94)
        self.assertIn("python3-flake8", commands[1])
        self.assertEqual(commands[2][:2], ["docker", "create"])
        self.assertTrue(commands[2][2].startswith("rhysd/actionlint@sha256:"))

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


if __name__ == "__main__":
    unittest.main()
