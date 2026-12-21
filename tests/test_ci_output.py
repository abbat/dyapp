"""Execute CI build steps with noisy fixture tools instead of native SDKs."""

import ast
import json
import os
from pathlib import Path
import re
import shlex
import subprocess
import tempfile
import unittest

import yaml

ROOT = Path(__file__).resolve().parents[1]
WORKFLOWS = ROOT / ".github/workflows"
TOOL = """#!/usr/bin/env python3
import json, os, sys
from pathlib import Path
status = int(os.environ['FIXTURE_STATUS'])
if (Path(sys.argv[0]).name == 'docker'
        and sys.argv[1:3] == ['image', 'inspect']):
    print('fixture-image')
    sys.exit(status)
Path(os.environ['FIXTURE_ARGS']).write_text(json.dumps(sys.argv[1:]))
if (Path(sys.argv[0]).name == 'docker' and status == 0
        and '--output' in sys.argv):
    output = sys.argv[sys.argv.index('--output') + 1]
    directory = Path(output.removeprefix('type=local,dest='))
    directory.mkdir(parents=True)
    (directory / 'manifest.json').write_text('fixture provenance')
    (directory / 'jna-fixture-hardened.aar').write_bytes(b'fixture')
if (Path(sys.argv[0]).name == 'gradlew'
        and os.environ.get('FIXTURE_REQUIRE_JNA') == '1'):
    argument = next(arg for arg in sys.argv
                    if arg.startswith('-Pdyapp.jnaNativeDir='))
    directory = Path(argument.partition('=')[2])
    present = (directory / 'manifest.json').is_file()
    if not directory.is_absolute() or not present:
        print('FAILURE: Build failed with an exception.')
        print('* What went wrong:\\nmissing prepared JNA bundle\\n* Try:')
        sys.exit(9)
print('passing compiler progress', file=sys.stderr)
if Path(sys.argv[0]).name == 'cargo':
    print(json.dumps({'reason': 'build-finished', 'success': status == 0}))
else:
    print('passing compiler progress')
if status:
    if Path(sys.argv[0]).name == 'gradlew':
        print('FAILURE: Build failed with an exception.')
        print('* What went wrong:\\nfixture compilation failed\\n* Try:')
        print('passing compiler help')
    elif Path(sys.argv[0]).name == 'docker':
        print('ERROR: failed to solve: fixture compilation failed',
              file=sys.stderr)
    else:
        prefix = 'error:'
        if Path(sys.argv[0]).name != 'cargo':
            prefix = 'Fixture.swift:7:3: error:'
        print(prefix + ' fixture compilation failed', file=sys.stderr)
sys.exit(status)
"""


def step(
    job: str, name: str, workflow_name: str = "codeql.yml"
) -> tuple[str, str]:
    workflow = yaml.safe_load((WORKFLOWS / workflow_name).read_text())
    selected = next(
        item
        for item in workflow["jobs"][job]["steps"]
        if item.get("name") == name
    )
    command = selected["run"]
    directory = selected.get("working-directory", ".")
    assert isinstance(command, str) and isinstance(directory, str)
    command = re.sub(
        r"(?:\.\./)*tools/scripts/run-check\.py",
        shlex.quote(str(ROOT / "tools/scripts/run-check.py")),
        command,
    )
    return command, directory


def execute(
    root: Path,
    job: str,
    name: str,
    status: int,
    *,
    prepare: bool = False,
    require_jna: bool = False,
    workflow_name: str = "codeql.yml",
    platform: str = "desktop",
) -> subprocess.CompletedProcess[str]:
    binaries = root / "bin"
    binaries.mkdir()
    android = root / "clients/android"
    android.mkdir(parents=True)
    for tool in [
        binaries / "cargo",
        binaries / "docker",
        binaries / "xcodebuild",
        android / "gradlew",
    ]:
        tool.write_text(TOOL)
        tool.chmod(0o755)
    (root / "build/prototype-review").mkdir(parents=True)
    command, directory = step(job, name, workflow_name)
    if workflow_name == "prototype-review.yml":
        selection, _ = step(job, "select platform", workflow_name)
        command = "\n".join(
            [selection, 'set -a; source "$GITHUB_ENV"; set +a', command]
        )
    if prepare:
        preparation, _ = step("kotlin", "prepare JNA")
        command = "\n".join(
            [
                f"cd {shlex.quote(str(root))}",
                preparation,
                f"cd {shlex.quote(str(root / directory))}",
                command,
            ]
        )
    return subprocess.run(
        ["/bin/bash", "-e", "-c", command],
        cwd=root / directory,
        env=dict(
            os.environ,
            PATH=f"{binaries}:{os.environ['PATH']}",
            FIXTURE_STATUS=str(status),
            FIXTURE_ARGS=str(root / "arguments.json"),
            GITHUB_WORKSPACE=str(root),
            GITHUB_ENV=str(root / "github-env"),
            PROTOTYPE_PLATFORM=platform,
            DYAPP_CHECK_LOG_DIR=str(root / "build/check-output"),
            FIXTURE_REQUIRE_JNA="1" if require_jna else "0",
        ),
        capture_output=True,
        text=True,
        check=False,
        timeout=15,
    )


class CiOutputTests(unittest.TestCase):
    def test_workflow_builds_capture_both_streams_and_keep_exit_status(
        self,
    ) -> None:
        cases = [
            ("kotlin", "build", "android-build"),
            ("kotlin", "prepare JNA", "docker"),
            ("swift", "build", "apple-build"),
            ("rust-analysis", "diagnostics", "clippy"),
        ]
        expected_argument = {
            "kotlin": ":app:compileDebugKotlin",
            "swift": "generic/platform=iOS Simulator",
            "rust-analysis": "--message-format=json",
        }
        for job, name, check in cases:
            for status in (0, 7):
                with self.subTest(job=job, status=status):
                    with tempfile.TemporaryDirectory() as directory:
                        root = Path(directory)
                        result = execute(root, job, name, status)
                        self.assertEqual(
                            result.returncode, status, result.stdout
                        )
                        self.assertEqual(result.stderr, "")
                        self.assertNotIn("passing compiler", result.stdout)
                        if status == 0:
                            self.assertEqual(result.stdout, f"OK {check}\n")
                        else:
                            self.assertIn(f"FAIL {check}:", result.stdout)
                            self.assertIn(
                                "fixture compilation failed", result.stdout
                            )
                            self.assertIn(
                                ": raw captured output", result.stdout
                            )
                        logs = list(
                            (root / "build/check-output").glob("*.log")
                        )
                        self.assertEqual(len(logs), 1)
                        self.assertIn(
                            "passing compiler progress", logs[0].read_text()
                        )
                        self.assertIn(
                            "jna-native-export"
                            if name == "prepare JNA"
                            else expected_argument[job],
                            json.loads((root / "arguments.json").read_text()),
                        )
                        if job == "rust-analysis":
                            expected = {
                                "reason": "build-finished",
                                "success": status == 0,
                            }
                            self.assertEqual(
                                (root / "clippy.json").read_text(),
                                json.dumps(expected) + "\n",
                            )
                            self.assertNotIn('"reason"', result.stdout)

    def test_kotlin_dependency_setup_precedes_tracing_without_compiling(
        self,
    ) -> None:
        workflow = yaml.safe_load((WORKFLOWS / "codeql.yml").read_text())
        names = [
            item.get("name") for item in workflow["jobs"]["kotlin"]["steps"]
        ]
        self.assertLess(
            names.index("prepare JNA"),
            names.index("resolve kotlin dependencies"),
        )
        self.assertLess(
            names.index("resolve kotlin dependencies"), names.index("init")
        )
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            result = execute(root, "kotlin", "resolve kotlin dependencies", 0)
            self.assertEqual(
                result.returncode, 0, result.stdout + result.stderr
            )
            arguments = json.loads((root / "arguments.json").read_text())
            self.assertIn(":app:dependencies", arguments)
            self.assertIn("debugCompileClasspath", arguments)
            self.assertNotIn(":app:compileDebugKotlin", arguments)
            self.assertNotIn("assembleDebug", arguments)

    def test_kotlin_cold_cache_requires_a_new_gradle_home(self) -> None:
        workflow = yaml.safe_load((WORKFLOWS / "codeql.yml").read_text())
        steps = workflow["jobs"]["kotlin"]["steps"]
        java = next(
            item for item in steps if item.get("name") == "install java"
        )
        self.assertEqual(
            java["with"]["cache"],
            "${{ !inputs.cold_kotlin_cache && 'gradle' || '' }}",
        )
        names = [item.get("name") for item in steps]
        self.assertLess(
            names.index("select a fresh Gradle user home"),
            names.index("resolve kotlin dependencies"),
        )
        command, directory = step("kotlin", "select a fresh Gradle user home")
        scratch = ROOT / "build" / "tmp"
        scratch.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=scratch) as temporary:
            root = Path(temporary)
            env_file = root / "github-env"
            env = {
                "PATH": os.environ["PATH"],
                "GITHUB_WORKSPACE": str(root),
                "GITHUB_ENV": str(env_file),
            }
            args = ["bash", "-ec", command]
            first = subprocess.run(
                args,
                cwd=root / directory,
                env=env,
                capture_output=True,
                check=False,
            )
            self.assertEqual(first.returncode, 0, first.stderr)
            home = root / "build/codeql-cold-gradle"
            self.assertEqual(list(home.iterdir()), [])
            assignment = f"GRADLE_USER_HOME={home}\n"
            self.assertEqual(env_file.read_text(), assignment)
            reused = subprocess.run(
                args,
                cwd=root / directory,
                env=env,
                capture_output=True,
                check=False,
            )
            self.assertNotEqual(reused.returncode, 0)
            self.assertEqual(env_file.read_text(), assignment)

    def test_tagged_native_artifacts_do_not_restore_mutable_caches(
        self,
    ) -> None:
        workflow = yaml.safe_load((WORKFLOWS / "ci.yml").read_text())
        for job in ("linux", "ios-build", "apple-macos"):
            with self.subTest(job=job):
                caches = [
                    item["with"]
                    for item in workflow["jobs"][job]["steps"]
                    if item.get("uses", "").startswith("Swatinem/rust-cache@")
                ]
                self.assertEqual(len(caches), 1)
                self.assertEqual(
                    caches[0]["lookup-only"],
                    "${{ startsWith(github.ref, 'refs/tags/') }}",
                )
                self.assertEqual(
                    caches[0]["save-if"],
                    "${{ github.ref == 'refs/heads/main' }}",
                )

    def test_kotlin_build_requires_the_exported_jna_directory(self) -> None:
        workflow = yaml.safe_load((WORKFLOWS / "codeql.yml").read_text())
        names = [
            item.get("name") for item in workflow["jobs"]["kotlin"]["steps"]
        ]
        cache = next(
            index
            for index, item in enumerate(workflow["jobs"]["kotlin"]["steps"])
            if item.get("uses", "").startswith("Swatinem/rust-cache@")
        )
        self.assertLess(cache, names.index("prepare JNA"))
        self.assertLess(names.index("prepare JNA"), names.index("init"))
        for prepared in (False, True):
            with (
                self.subTest(prepared=prepared),
                tempfile.TemporaryDirectory() as directory,
            ):
                root = Path(directory)
                result = execute(
                    root,
                    "kotlin",
                    "build",
                    0,
                    prepare=prepared,
                    require_jna=True,
                )
                self.assertEqual(
                    result.returncode, 0 if prepared else 9, result.stdout
                )
                arguments = json.loads((root / "arguments.json").read_text())
                self.assertIn(
                    "-Pdyapp.jnaNativeDir="
                    + str(root / "build/codeql-jna-native"),
                    arguments,
                )
                if not prepared:
                    self.assertIn("missing prepared JNA bundle", result.stdout)

    def test_prototype_steps_keep_real_capture_mapping_and_exit_status(
        self,
    ) -> None:
        cases = [
            ("prepare existing capture image", "docker", "build"),
            ("verify capture readiness", "ui-tests", "run"),
            ("capture", "ui-tests", "run"),
        ]
        for name, check, operation in cases:
            for status in (0, 7):
                with (
                    self.subTest(step=name, status=status),
                    tempfile.TemporaryDirectory(dir=ROOT / "build") as folder,
                ):
                    root = Path(folder)
                    result = execute(
                        root,
                        "capture",
                        name,
                        status,
                        workflow_name="prototype-review.yml",
                    )
                    self.assertEqual(
                        result.returncode,
                        status,
                        result.stdout + result.stderr,
                    )
                    self.assertEqual(result.stderr, "")
                    self.assertNotIn("passing compiler", result.stdout)
                    if status == 0:
                        self.assertEqual(result.stdout, f"OK {check}\n")
                    else:
                        self.assertIn(f"FAIL {check}:", result.stdout)
                    arguments = json.loads(
                        (root / "arguments.json").read_text()
                    )
                    self.assertIn("compose", arguments)
                    self.assertIn(operation, arguments)

    def test_android_prototype_uses_its_mounts_and_inventory(self) -> None:
        for name in ("verify capture readiness", "capture"):
            for status in (0, 7):
                with (
                    self.subTest(step=name, status=status),
                    tempfile.TemporaryDirectory(dir=ROOT / "build") as folder,
                ):
                    root = Path(folder)
                    result = execute(
                        root,
                        "capture",
                        name,
                        status,
                        workflow_name="prototype-review.yml",
                        platform="android",
                    )
                    self.assertEqual(result.returncode, status, result.stdout)
                    arguments = json.loads(
                        (root / "arguments.json").read_text()
                    )
                    self.assertIn("prototype-shots-android", arguments)
                    self.assertIn("android", arguments)
                    self.assertNotIn("stickers-ready", arguments)
                    if name == "verify capture readiness":
                        self.assertEqual(arguments[-1], "chat-forward-dialog")
                    else:
                        self.assertEqual(arguments[-1], "android")

    def test_prototype_validates_the_selected_capture_outputs(self) -> None:
        expected = {
            "desktop": "build/ux-research/prototype/criteria.json",
            "android": "build/ux-research/prototype-android/layout.json",
        }
        for platform, output in expected.items():
            with tempfile.TemporaryDirectory(dir=ROOT / "build") as folder:
                root = Path(folder)
                result = execute(
                    root,
                    "capture",
                    "validate in capture image",
                    0,
                    workflow_name="prototype-review.yml",
                    platform=platform,
                )
                self.assertEqual(result.returncode, 0, result.stderr)
                arguments = json.loads((root / "arguments.json").read_text())
                self.assertEqual(arguments[-1], output)

    def test_prototype_rejects_an_unknown_platform_before_docker(self) -> None:
        with tempfile.TemporaryDirectory(dir=ROOT / "build") as folder:
            root = Path(folder)
            result = execute(
                root,
                "capture",
                "capture",
                0,
                workflow_name="prototype-review.yml",
                platform="unknown",
            )
            self.assertEqual(result.returncode, 2)
            self.assertFalse((root / "arguments.json").exists())

    def test_every_declared_frontend_has_a_diagnostic_policy(self) -> None:
        policies = json.loads(
            (ROOT / "tools/scripts/check-output.json").read_text()
        )
        paths = [
            path
            for folder in ("tests/scripts", "tools/scripts")
            for path in (ROOT / folder).glob("*.py")
        ]
        checked = 0
        for path in paths:
            for call in ast.walk(ast.parse(path.read_text())):
                if not (
                    isinstance(call, ast.Call)
                    and isinstance(call.func, ast.Name)
                    and call.func.id == "wrap"
                    and call.args
                    and isinstance(call.args[0], ast.Constant)
                    and isinstance(call.args[0].value, str)
                ):
                    continue
                with self.subTest(frontend=path.name):
                    self.assertIn(call.args[0].value, policies)
                checked += 1
        self.assertGreater(checked, 0)

    def test_workflow_check_labels_have_a_diagnostic_policy(self) -> None:
        policies = json.loads(
            (ROOT / "tools/scripts/check-output.json").read_text()
        )
        invocation = re.compile(
            r"\brun-check\.py\s+--log-dir\s+\S+\s+([\w-]+)\s+--\s"
        )
        for path in sorted(WORKFLOWS.glob("*.yml")):
            workflow = yaml.safe_load(path.read_text())
            for name, job in workflow["jobs"].items():
                for step in job.get("steps", []):
                    command = step.get("run") or ""
                    script = command.replace("\\\n", " ")
                    for label in invocation.findall(script):
                        with self.subTest(workflow=path.name, job=name):
                            self.assertIn(label, policies)

    def test_no_workflow_bypasses_capture_with_raw_mode(self) -> None:
        paths = sorted(WORKFLOWS.glob("*.yml"))
        self.assertTrue(paths)
        for path in paths:
            workflow = yaml.safe_load(path.read_text())
            for job in workflow["jobs"].values():
                for item in job.get("steps", []):
                    command = item.get("run", "")
                    with self.subTest(
                        workflow=path.name, step=item.get("name")
                    ):
                        self.assertNotRegex(
                            command, r"(?<![\w-])--raw(?:\s|$)"
                        )


if __name__ == "__main__":
    unittest.main()
