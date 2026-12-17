"""Negative controls for CI inventory, isolation and Gradle diagnostics."""

from collections.abc import Sequence
import importlib.util
import json
import os
import socket
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]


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


class FinalChecks(unittest.TestCase):
    def test_advisory_scorecard_reports_low_scores_and_rejects_bad_json(
        self,
    ) -> None:
        Path("build/tmp").mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir="build/tmp") as directory:
            report = Path(directory) / "scorecard.json"
            summary = Path(directory) / "summary.md"
            command = [
                sys.executable,
                str(ROOT / "tests/scripts/check-scorecard.py"),
                "--advisory",
                "--summary",
                str(summary),
                str(report),
            ]
            env = dict(os.environ, DYAPP_CHECK_LOG_DIR=directory)
            report.write_text(
                json.dumps({"score": 6.9, "checks": []}), encoding="utf-8"
            )
            result = subprocess.run(
                command, capture_output=True, text=True, check=True, env=env
            )
            self.assertEqual(result.stdout, "OK scorecard\n")
            content = summary.read_text(encoding="utf-8")
            self.assertIn("Advisory: score is below the baseline", content)

            report.write_text("{", encoding="utf-8")
            invalid = subprocess.run(
                command, capture_output=True, text=True, check=False, env=env
            )
            self.assertNotEqual(invalid.returncode, 0)
            self.assertIn("JSONDecodeError", invalid.stdout)
            self.assertEqual(summary.read_text(encoding="utf-8"), content)

    def test_pr_scope_is_conservative(self) -> None:
        script = ROOT / "tools/scripts/ci-pr-scope.py"
        spec = importlib.util.spec_from_file_location("ci_pr_scope", script)
        assert spec is not None and spec.loader is not None
        planner = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(planner)
        ios = b"clients/ios/DYApp/Settings.swift"
        android = b"clients/android/app/src/main/Settings.kt"
        cases = [
            ([], "full"),
            ([ios], "ios"),
            ([android], "android"),
            ([ios, android], "mobile"),
            ([b"docs/development/pr-review.md"], "docs"),
            ([b"README.md"], "docs"),
            ([b"docs/security/controls.csv"], "full"),
            (
                [
                    b"tests/scripts/pr-guard.py",
                    b"tests/test_pr_guard.py",
                    b"docs/development/pr-review.md",
                ],
                "guard",
            ),
            ([ios, b"docs/development/pr-review.md"], "ios"),
            ([b"tools/scripts/build-apple-core.sh"], "ios"),
            ([b"tests/scripts/linux-test.sh"], "linux"),
            (
                [b"tools/scripts/build-macos-client.py", android],
                "android+macos",
            ),
            ([b"tests/scripts/check-windows-icon.py"], "windows"),
            (
                [b"tests/scripts/pr-guard.py", b"tools/scripts/unknown.py"],
                "full",
            ),
            ([ios, b"clients/ios/project.yml"], "full"),
            ([ios, b"rust/ffi/src/lib.rs"], "full"),
            ([ios, b"Cargo.lock"], "full"),
            ([android, b".github/workflows/ci.yml"], "full"),
        ]
        for paths, expected in cases:
            with self.subTest(paths=paths):
                self.assertEqual(planner.scope(paths), expected)

    def test_pr_scope_uses_both_paths_of_a_rename_and_deleted_paths(
        self,
    ) -> None:
        Path("build/tmp").mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir="build/tmp") as directory:
            root = Path(directory).resolve()

            def git(*args: str) -> str:
                return subprocess.check_output(
                    [
                        "git",
                        "-c",
                        "user.name=CI",
                        "-c",
                        "user.email=ci@example.com",
                        "-c",
                        "core.hooksPath=/dev/null",
                        *args,
                    ],
                    cwd=root,
                    text=True,
                ).strip()

            git("init", "--quiet")
            path = root / "clients/ios/Search.swift"
            path.parent.mkdir(parents=True)
            path.write_text("let query = 1\n", encoding="utf-8")
            git("add", ".")
            git("commit", "--quiet", "-m", "Add Swift fixture")
            base = git("rev-parse", "HEAD")
            (root / "docs").mkdir()

            def check_scope(expected: str) -> None:
                output = root / "scope-output"
                subprocess.run(
                    [
                        sys.executable,
                        "-B",
                        str(ROOT / "tools/scripts/ci-pr-scope.py"),
                        base,
                        git("rev-parse", "HEAD"),
                    ],
                    cwd=root,
                    check=True,
                    env=dict(
                        os.environ,
                        GITHUB_EVENT_NAME="pull_request",
                        GITHUB_OUTPUT=str(output),
                    ),
                )
                self.assertEqual(
                    output.read_text(encoding="utf-8").splitlines()[-1],
                    f"scope={expected}",
                )

            git("mv", "clients/ios/Search.swift", "docs/search.md")
            git("commit", "--quiet", "-m", "Move fixture")
            check_scope("ios")
            git("rm", "--quiet", "docs/search.md")
            git("commit", "--quiet", "-m", "Delete Swift fixture")
            check_scope("ios")

    def test_summary_rejects_empty_missing_cancelled_and_skipped_jobs(
        self,
    ) -> None:
        good: dict[str, object] = {
            name: {"result": "success"}
            for name in (
                "core",
                "docker",
                "docker-emulators",
                "linux",
                "ios-build",
                "apple",
                "apple-macos",
                "windows",
            )
        }
        missing = {
            name: value for name, value in good.items() if name != "apple"
        }
        cases = [
            (good, True),
            ({}, False),
            ([], False),
            (dict(good, apple={"result": "failure"}), False),
            (dict(good, apple={"result": "cancelled"}), False),
            (dict(good, apple={"result": "skipped"}), False),
            (missing, False),
        ]
        with tempfile.TemporaryDirectory() as directory:
            for data, accepted in cases:
                result = subprocess.run(
                    [
                        sys.executable,
                        str(ROOT / "tests/scripts/check-ci-results.py"),
                    ],
                    capture_output=True,
                    text=True,
                    check=False,
                    env=dict(
                        os.environ,
                        RESULTS=json.dumps(data),
                        DYAPP_CHECK_LOG_DIR=directory,
                    ),
                )
                self.assertEqual(result.returncode, int(not accepted))
                if accepted:
                    self.assertEqual(result.stdout, "OK ci-results\n")
                else:
                    self.assertTrue(
                        result.stdout.startswith("FAIL ci-results:")
                    )
                    self.assertNotIn("'success'", result.stdout)
                    self.assertNotIn('"outputs"', result.stdout)

    def test_selective_summary_enforces_the_plan(self) -> None:
        selected = {"plan", "core", "ios-build", "apple"}
        skipped = {
            "docker",
            "docker-emulators",
            "linux",
            "apple-macos",
            "windows",
        }
        good = {name: {"result": "success"} for name in selected}
        good.update({name: {"result": "skipped"} for name in skipped})
        lightweight = {
            name: {"result": "success" if name == "plan" else "skipped"}
            for name in good
        }
        cases = [
            ("docs", lightweight, 0),
            ("guard", lightweight, 0),
            ("guard", dict(lightweight, plan={"result": "cancelled"}), 1),
            ("guard", dict(lightweight, core={"result": "success"}), 1),
            ("unknown", lightweight, 1),
            ("ios+unknown", good, 1),
            ("ios", good, 0),
            ("ios", dict(good, apple={"result": "skipped"}), 1),
            ("ios", dict(good, plan={"result": "failure"}), 1),
            ("ios", dict(good, linux={"result": "failure"}), 1),
            ("ios", {name: good[name] for name in good.keys() - {"plan"}}, 1),
            ("", good, 1),
        ]
        Path("build/tmp").mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir="build/tmp") as directory:
            for scope, results, exit_code in cases:
                result = subprocess.run(
                    [
                        sys.executable,
                        str(ROOT / "tests/scripts/check-ci-results.py"),
                    ],
                    env=dict(
                        os.environ,
                        CI_SCOPE=scope,
                        RESULTS=json.dumps(results),
                        DYAPP_CHECK_LOG_DIR=directory,
                    ),
                    capture_output=True,
                    text=True,
                    check=False,
                )
                self.assertEqual(result.returncode, exit_code, result.stdout)

    def test_isolation_default_raw_and_root_rejection_bind_to_map(
        self,
    ) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            status, control = root / "status", root / "docker.sock"
            script_source = ROOT / "tests/scripts/check-container-isolation.sh"
            source = script_source.read_text()
            # The actual checker reads controlled OS facts; production gets
            # no environment override or test-only bypass.
            source = source.replace("/proc/self/status", str(status))
            source = source.replace("/var/run/docker.sock", str(control))
            source = source.replace("/tmp/.X11-unix/X0", str(root / "X0"))
            script = root / "isolation.sh"
            script.write_text(source)
            identity = root / "id"
            identity.write_text(
                "#!/bin/sh\nprintf '%s\\n' \"$DYAPP_FIXTURE_UID\"\n"
            )
            identity.chmod(0o755)

            def run(
                uid: str = "1000", args: Sequence[str] = ()
            ) -> subprocess.CompletedProcess[str]:
                return subprocess.run(
                    ["bash", str(script), *args],
                    capture_output=True,
                    text=True,
                    env=dict(
                        os.environ,
                        PATH=f"{directory}:{os.environ['PATH']}",
                        DYAPP_FIXTURE_UID=uid,
                    ),
                )

            def facts(capabilities: int = 0, privileges: int = 1) -> None:
                status.write_text(
                    f"CapEff:\t{capabilities:016x}\n"
                    f"NoNewPrivs:\t{privileges}\n"
                )

            facts()
            good = run()
            self.assertEqual(good.returncode, 0, good.stdout + good.stderr)
            self.assertEqual(good.stdout, "OK container-isolation\n")
            raw = run(args=("--raw",))
            self.assertEqual(raw.returncode, 0)
            self.assertIn("Container isolation verified:", raw.stdout)
            bad = run(uid="0")
            self.assertEqual(bad.returncode, 1)
            self.assertIn("Runtime must not be root", bad.stdout)
            policies = json.loads(
                (ROOT / "tools/scripts/check-output.json").read_text()
            )
            self.assertIn(
                f"FIX: {policies['container-isolation']['fix']}\n", bad.stdout
            )
            for capabilities, privileges in [(1, 1), (0, 0)]:
                facts(capabilities, privileges)
                self.assertEqual(run().returncode, 1)
            facts()
            with socket.socket(socket.AF_UNIX) as endpoint:
                endpoint.bind(str(control))
                self.assertEqual(run().returncode, 1)

    def test_network_android_args_fail_before_setup(self) -> None:
        commands = [
            [
                sys.executable,
                str(ROOT / "tests/scripts/network-test.py"),
                "--invalid",
            ],
            ["bash", str(ROOT / "tools/scripts/build-android-release.sh")],
        ]
        with tempfile.TemporaryDirectory() as directory:
            for command in commands:
                result = subprocess.run(
                    command,
                    capture_output=True,
                    text=True,
                    check=False,
                    env=dict(os.environ, DYAPP_CHECK_LOG_DIR=directory),
                )
                self.assertEqual(result.returncode, 1, result.stdout)
                self.assertTrue(result.stdout.startswith("FAIL "))
                self.assertIn(
                    "Usage:", result.stdout.replace("usage:", "Usage:")
                )

    def test_ascii_terminal_keeps_unicode_raw_evidence_and_child_status(
        self,
    ) -> None:
        with tempfile.TemporaryDirectory() as directory:
            program = (
                "import os; os.write(1, "
                "bytes([101,114,114,111,114,58,32,226,152,131,10])); "
                "raise SystemExit(23)"
            )
            result = subprocess.run(
                [
                    sys.executable,
                    str(ROOT / "tools/scripts/run-check.py"),
                    "--log-dir",
                    directory,
                    "cargo",
                    "--",
                    sys.executable,
                    "-c",
                    program,
                ],
                capture_output=True,
                text=True,
                check=False,
                env=dict(os.environ, PYTHONIOENCODING="ascii"),
            )
            self.assertEqual(result.returncode, 23, result.stdout)
            self.assertTrue(result.stdout.startswith("FAIL cargo:"))
            self.assertIn("\\u2603", result.stdout)
            logs = list(Path(directory).glob("*.log"))
            self.assertEqual(len(logs), 1)
            self.assertIn(bytes([226, 152, 131]), logs[0].read_bytes())

    def test_nested_frames_use_only_mapped_fix_and_keep_status(self) -> None:
        known = "docs/testing/docker.md#troubleshooting"
        unknown = "docs/missing.md#unknown"
        for fix in (known, unknown):
            frame = (
                f"FAIL docker: fixture failure\nFIX: {fix}\n"
                "DETAILS:\nactual-failing-item\n"
            )
            with tempfile.TemporaryDirectory() as directory:
                result = subprocess.run(
                    [
                        sys.executable,
                        str(ROOT / "tools/scripts/run-check.py"),
                        "--log-dir",
                        directory,
                        "docker",
                        "--",
                        sys.executable,
                        "-c",
                        f"print({frame!r}); raise SystemExit(23)",
                    ],
                    capture_output=True,
                    text=True,
                    check=False,
                )
                self.assertEqual(result.returncode, 23)
                self.assertEqual(
                    sum(
                        line.startswith("FAIL ")
                        for line in result.stdout.splitlines()
                    ),
                    1,
                )
                self.assertEqual(result.stdout.count("\nFIX:"), 1)
                self.assertIn(f"FIX: {known}\n", result.stdout)
                self.assertIn("actual-failing-item", result.stdout)
                if fix == unknown:
                    self.assertNotIn(unknown, result.stdout)
                logs = list(Path(directory).glob("*.log"))
                self.assertEqual(len(logs), 1)
                self.assertIn(fix, logs[0].read_text())

    def test_nested_keeps_every_inner_frame_but_not_later_output(self) -> None:
        # The inner wrapper strips the FAIL header of the second frame.
        output = (
            "FAIL docker: first\n"
            "FIX: docs/testing/docker.md#troubleshooting\n"
            "DETAILS:\nfirst-item\na.log: raw captured output\n"
            "second-item\nb.log: raw captured output\n"
            "cleanup progress\n"
        )
        with tempfile.TemporaryDirectory() as directory:
            result = subprocess.run(
                [
                    sys.executable,
                    str(ROOT / "tools/scripts/run-check.py"),
                    "--log-dir",
                    directory,
                    "docker",
                    "--",
                    sys.executable,
                    "-c",
                    f"print({output!r}); raise SystemExit(2)",
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(result.returncode, 2)
            self.assertIn("first-item", result.stdout)
            self.assertIn("second-item", result.stdout)
            self.assertNotIn("cleanup progress", result.stdout)

    def test_archived_gradle_failure_excludes_passing_tasks_and_try_help(
        self,
    ) -> None:
        failure = (
            "> Task :app:compileReleaseKotlin UP-TO-DATE\n"
            "FAILURE: Build failed with an exception.\n\n* What went wrong:\n"
            "Execution failed for task ':app:lintVitalAnalyzeRelease'.\n"
            "> Could not resolve com.android.tools.lint:lint-gradle:32.4.1.\n"
            "  > No cached version available for offline mode.\n"
            "* Try:\n> Run with --stacktrace option.\nBUILD FAILED in 12s\n"
        )
        with tempfile.TemporaryDirectory() as directory:
            result = subprocess.run(
                [
                    sys.executable,
                    str(ROOT / "tools/scripts/run-check.py"),
                    "--log-dir",
                    directory,
                    "docker",
                    "--",
                    sys.executable,
                    "-c",
                    f"print({failure!r}); raise SystemExit(7)",
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(result.returncode, 7)
            self.assertIn("lintVitalAnalyzeRelease", result.stdout)
            self.assertIn("No cached version", result.stdout)
            self.assertNotIn("UP-TO-DATE", result.stdout)
            self.assertNotIn("--stacktrace", result.stdout)


if __name__ == "__main__":
    unittest.main()
