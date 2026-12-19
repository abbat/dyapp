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
