"""Build-only CI setup must not fetch unrelated quality or UI tools."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import tomllib
import unittest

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


class CiSetupTest(unittest.TestCase):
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


if __name__ == "__main__":
    unittest.main()
