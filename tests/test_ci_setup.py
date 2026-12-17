"""Build-only CI setup must not fetch unrelated quality or UI tools."""

import json
import os
from pathlib import Path
import subprocess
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
if name in ("docker", "curl"):
    sys.exit(94)
if name == "sudo" and sys.argv[1] != "apt-get":
    sys.exit(95)
"""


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
