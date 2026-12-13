"""Quiet check output preserves failures and full raw evidence."""

from collections.abc import Sequence
import json
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]


class CheckOutput(unittest.TestCase):
    def run_check(
        self, directory: str | Path, name: str, command: Sequence[str]
    ) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [
                sys.executable,
                "-B",
                str(ROOT / "tools/scripts/run-check.py"),
                "--log-dir",
                str(directory),
                name,
                "--",
                *command,
            ],
            cwd=ROOT,
            text=True,
            capture_output=True,
            check=False,
        )

    def test_noisy_success_is_one_ok_line(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            result = self.run_check(
                directory,
                "flake8",
                [sys.executable, "-c", "print('passing progress')"],
            )
            self.assertEqual(result.returncode, 0)
            self.assertEqual(result.stdout, "OK flake8\n")
            self.assertEqual(result.stderr, "")

    def test_run_report_has_duration_and_exit_without_arguments(self) -> None:
        for code in (0, 7):
            with (
                self.subTest(code=code),
                tempfile.TemporaryDirectory() as directory,
            ):
                result = self.run_check(
                    directory,
                    "flake8",
                    [sys.executable, "-c", f"raise SystemExit({code})"],
                )
                self.assertEqual(result.returncode, code)
                reports = list(Path(directory).glob("flake8-*.json"))
                self.assertEqual(len(reports), 1)
                payload = json.loads(reports[0].read_text())
                self.assertEqual(
                    payload,
                    {
                        "schema_version": 1,
                        "check": "flake8",
                        "exit_code": code,
                        "duration_ms": payload["duration_ms"],
                    },
                )
                self.assertIsInstance(payload["duration_ms"], int)
                self.assertGreaterEqual(payload["duration_ms"], 0)
                self.assertNotIn("command", payload)

    def test_actual_python_check_and_third_party_failures(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            report = root / "TEST-empty.xml"
            report.write_text('<testsuite tests="0"/>')
            bad = root / "bad.py"
            bad.write_text("bad =\n")
            commands = {
                "junit": [
                    sys.executable,
                    str(ROOT / "tests/scripts/check-junit-results.py"),
                    "--raw",
                    str(root),
                ],
                "flake8": [sys.executable, "-m", "flake8", str(bad)],
            }
            for name, command in commands.items():
                result = self.run_check(root, name, command)
                self.assertNotEqual(result.returncode, 0)
                lines = result.stdout.splitlines()
                self.assertTrue(lines[0].startswith(f"FAIL {name}:"))
                self.assertTrue(lines[1].startswith("FIX: docs/"))
                self.assertEqual(lines[2], "DETAILS:")
                self.assertNotIn("Traceback", result.stdout)
                self.assertEqual(result.stderr, "")
                if name == "flake8":
                    self.assertIn("E999", result.stdout)
                else:
                    self.assertIn("Empty JUnit inventory", result.stdout)

    def test_actual_node_fixture_checks_keep_failure_diagnostics(self) -> None:
        for name in (
            "web-profile-view-fixtures",
            "web-received-view-fixtures",
            "web-search-recovery-fixtures",
        ):
            with (
                self.subTest(name=name),
                tempfile.TemporaryDirectory() as directory,
            ):
                fixture = Path(directory) / "controlled.mjs"
                fixture.write_text(
                    "import test from 'node:test';\n"
                    "import assert from 'node:assert/strict';\n"
                    "test('node assertion', () => assert.equal(1, 2));\n"
                )
                result = self.run_check(
                    directory,
                    name,
                    ["node", "--test", "--test-reporter=spec", str(fixture)],
                )
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("node assertion", result.stdout)
                self.assertIn("AssertionError", result.stdout)
                self.assertIn("controlled.mjs", result.stdout)
                self.assertNotIn("Unmapped check", result.stdout)

    def test_untrusted_input_failure_keeps_inventory_diagnostic(self) -> None:
        diagnostic = "missing inventory row: prost rust/ffi/src/lib.rs#receive"
        with tempfile.TemporaryDirectory() as directory:
            result = self.run_check(
                directory,
                "untrusted-inputs",
                [sys.executable, "-c", f"print({diagnostic!r}); exit(1)"],
            )
        self.assertEqual(result.returncode, 1)
        self.assertIn(diagnostic, result.stdout)
        self.assertIn(
            "FIX: docs/security/threat-model.md#input-inventory", result.stdout
        )
        self.assertNotIn("Unmapped check", result.stdout)

    def test_json_failure_omits_passing_metadata(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            payload = '{"errors":["broken fixture"],"passing":100}'
            command = f"print({payload!r}); exit(4)"
            result = self.run_check(
                directory, "json-check", [sys.executable, "-c", command]
            )
            self.assertEqual(result.returncode, 4)
            self.assertIn("broken fixture", result.stdout)
            self.assertNotIn("passing", result.stdout)

    def test_multiline_cargo_json_omits_passing_progress(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            payload = (
                '{"errors":["Checking fixture\\n'
                'error[E0308]: mismatch\\n --> src/main.rs:1:1"]}'
            )
            result = self.run_check(
                directory,
                "panics",
                [sys.executable, "-c", f"print({payload!r}); exit(1)"],
            )
            self.assertEqual(result.returncode, 1)
            self.assertIn("E0308", result.stdout)
            self.assertIn("src/main.rs:1:1", result.stdout)
            self.assertNotIn("Checking fixture", result.stdout)

    def test_actual_actionlint_shellcheck_and_rust_diagnostics(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            workflow = root / "fixture.yml"
            workflow.write_text(
                "on: push\njobs:\n  bad:\n    runs-on: ubuntu-latest\n"
                "    steps:\n      - run: echo ${{ unknown.value }}\n"
            )
            shell = root / "fixture.sh"
            shell.write_text("#!/bin/sh\necho $missing_var\n")
            crate = root / "crate"
            (crate / "src").mkdir(parents=True)
            (crate / "Cargo.toml").write_text(
                '[package]\nname="output-fixture"\nversion="0.0.0"\n'
                'edition="2021"\n'
            )
            (crate / "src/main.rs").write_text(
                'fn main() { let _value: u8 = "wrong"; }\n'
            )
            cases = [
                ("actionlint", ["actionlint", str(workflow)], "unknown"),
                ("shellcheck", ["shellcheck", str(shell)], "SC2086"),
                (
                    "sticker-webp-build",
                    [
                        "rustc",
                        str(crate / "src/main.rs"),
                        "-o",
                        str(root / "bin"),
                    ],
                    "E0308",
                ),
                (
                    "cargo",
                    [
                        "cargo",
                        "clippy",
                        "--offline",
                        "--target-dir",
                        str(root / "target"),
                        "--manifest-path",
                        str(crate / "Cargo.toml"),
                    ],
                    "E0308",
                ),
            ]
            for name, command, diagnostic in cases:
                with self.subTest(name=name):
                    result = self.run_check(root, name, command)
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn(diagnostic, result.stdout)
                    self.assertNotIn("Checking output-fixture", result.stdout)

    def test_typos_locations_survive_ascii_and_unicode_renderers(self) -> None:
        location = "./docs/testing/ui-testing.md:38:10"
        word = "".join(("P", "N"))
        error = f"error: `{word}` should be `ON`"
        for marker in ("   --> ", "   ╭▸ "):
            with (
                self.subTest(marker=marker),
                tempfile.TemporaryDirectory() as directory,
            ):
                payload = "\n".join(
                    (
                        "passing progress",
                        error,
                        marker + location,
                        "complete source context",
                    )
                )
                result = self.run_check(
                    directory,
                    "typos",
                    [sys.executable, "-c", f"print({payload!r}); exit(2)"],
                )
                self.assertEqual(result.returncode, 2)
                self.assertIn(error, result.stdout)
                self.assertIn(location, result.stdout)
                self.assertNotIn("passing progress", result.stdout)
                self.assertNotIn("complete source context", result.stdout)
                (log,) = Path(directory).glob("*.log")
                self.assertIn(payload, log.read_text())

    def test_large_unknown_failure_retains_raw_output(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            result = self.run_check(
                directory,
                "flake8",
                [
                    sys.executable,
                    "-c",
                    "print('P' * 400000); print('unknown cause'); exit(7)",
                ],
            )
            self.assertEqual(result.returncode, 7)
            self.assertNotIn("P" * 100, result.stdout)
            (log,) = Path(directory).glob("*.log")
            self.assertIn("P" * 400000, log.read_text())
            self.assertIn("unknown cause", log.read_text())
            self.assertIn(str(log), result.stdout)

    def test_missing_command_and_signal_remain_failures(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            missing = self.run_check(
                directory, "flake8", ["missing-check-fixture-command"]
            )
            self.assertEqual(missing.returncode, 127)
            stopped = self.run_check(
                directory,
                "flake8",
                [
                    sys.executable,
                    "-c",
                    "import os,signal; os.kill(os.getpid(), signal.SIGTERM)",
                ],
            )
            self.assertEqual(stopped.returncode, 128 + signal.SIGTERM)
            self.assertIn("signal 15", stopped.stdout)


if __name__ == "__main__":
    unittest.main()
