"""Image cleanup precedence and shell CLI preflight use real child statuses."""

import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
DOCKER = """#!/usr/bin/env python3
import os,sys
args=sys.argv[1:]
if args[0]=='run':
 if args[-1]=='keygen':
  if os.environ['DYAPP_FIXTURE_PRIMARY']=='23':
   print('error: keygen fixture failure',file=sys.stderr)
   raise SystemExit(23)
 elif args[-1]=='status':
  print('node stopped')
  raise SystemExit(3)
 elif '-d' not in args:
  raise SystemExit(1)
elif args[0]=='exec':
 if 'sh' in args: raise SystemExit(1)
 if 'status' in args: print('node running\\ndeny_entries 1')
elif args[0]=='logs': print('listening')
elif args[0]=='inspect': print(0 if '{{.State.ExitCode}}' in args else 'true')
elif args[0]=='volume':
 status=int(os.environ['DYAPP_FIXTURE_CLEANUP'])
 if status: print('error: cleanup fixture failure',file=sys.stderr)
 raise SystemExit(status)
"""


class ShellOutput(unittest.TestCase):
    def test_image_cleanup_failure_never_masks_primary_failure(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for name, code in [
                ("docker", DOCKER),
                ("sleep", "#!/bin/sh\nexit 0\n"),
            ]:
                path = root / name
                path.write_text(code)
                path.chmod(0o755)
            cases = [(0, 0, 0), (0, 19, 19), (23, 19, 23)]
            for primary, cleanup, expected in cases:
                result = subprocess.run(
                    ["bash", str(ROOT / "tests/scripts/image-test.sh")],
                    capture_output=True,
                    text=True,
                    check=False,
                    env=dict(
                        os.environ,
                        PATH=f"{root}:{os.environ['PATH']}",
                        DYAPP_VERBOSE="0",
                        DYAPP_CHECK_LOG_DIR=str(root),
                        DYAPP_FIXTURE_PRIMARY=str(primary),
                        DYAPP_FIXTURE_CLEANUP=str(cleanup),
                    ),
                )
                self.assertEqual(result.returncode, expected, result.stdout)
                if expected:
                    self.assertTrue(
                        result.stdout.startswith("FAIL image-test:")
                    )
                    self.assertIn("FIX: docs/", result.stdout)
                else:
                    self.assertEqual(result.stdout, "OK image-test\n")

    def test_image_smoke_drains_container_logs(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=build) as directory:
            docker = Path(directory) / "docker"
            docker.write_text(
                """#!/usr/bin/env python3
import os
import sys
command, *args = sys.argv[1:]
if command == 'run' and args[-1] == 'status':
    print('node stopped')
    sys.exit(3)
if command == 'run' and '-d' not in args and args[-1] != 'keygen':
    sys.exit(1)
if command == 'exec' and 'sh' in args:
    sys.exit(1)
if command == 'exec' and 'status' in args:
    print('node running')
    print('deny_entries 1')
if command == 'inspect':
    if '{{.State.ExitCode}}' in args:
        print(137 if os.environ['IMAGE_LOG_MODE'] == 'forced-stop' else 0)
    else:
        print('true')
if command == 'logs':
    if os.environ['IMAGE_LOG_MODE'] != 'missing':
        os.write(1, b'listening\\n')
    try:
        for _ in range(256):
            os.write(1, b'x' * 4095 + b'\\n')
    except BrokenPipeError:
        sys.exit(141)
    sys.exit(1 if os.environ['IMAGE_LOG_MODE'] == 'error' else 0)
"""
            )
            docker.chmod(0o755)
            search_path = f"{directory}{os.pathsep}{os.environ['PATH']}"
            for mode, expected in (
                ("ready", 0),
                ("missing", 1),
                ("error", 1),
                ("forced-stop", 1),
            ):
                with self.subTest(mode=mode):
                    result = subprocess.run(
                        [
                            "bash",
                            str(ROOT / "tests/scripts/image-test.sh"),
                            "--raw",
                        ],
                        capture_output=True,
                        text=True,
                        check=False,
                        timeout=15,
                        env=dict(
                            os.environ,
                            PATH=search_path,
                            IMAGE_LOG_MODE=mode,
                        ),
                    )
                    self.assertEqual(
                        result.returncode, expected, result.stderr[:256]
                    )

    def test_gradle_retry_reports_the_terminal_failure(self) -> None:
        retry = ROOT / "tests/scripts/android-gradle-retry.sh"
        runner = """
            set -euo pipefail
            sleep() { test "$1" = 15; }
            source "$1"
            shift
            run_gradle_with_mirror "$@"
        """
        gradle = """
            printf 'mirror=%s\n' "$DYAPP_GRADLE_CENTRAL_MIRROR"
            if [[ $DYAPP_GRADLE_CENTRAL_MIRROR == 1 ]]; then
                echo 'error: terminal Android lint failure' >&2
                exit 17
            fi
            printf 'Received status code 429 from server: %s\n' "$1" >&2
            exit 79
        """
        with tempfile.TemporaryDirectory(dir=ROOT / "build") as directory:
            root = Path(directory)
            for repository, code in (
                ("https://repo.maven.apache.org/maven2/", 17),
                ("https://other.invalid/maven2/", 79),
            ):
                with self.subTest(repository=repository):
                    logs = root / f"attempt logs {code}"
                    result = subprocess.run(
                        [
                            "bash",
                            "-c",
                            runner,
                            "--",
                            str(retry),
                            str(logs),
                            str(root),
                            "bash",
                            "-c",
                            gradle,
                            "--",
                            repository,
                        ],
                        capture_output=True,
                        text=True,
                        timeout=10,
                        check=False,
                    )
                    self.assertEqual(result.returncode, code, result.stderr)
                    first = (logs / "gradle-build-1.log").read_text()
                    self.assertIn("mirror=0", first)
                    self.assertIn("429 from server", first)
                    second = logs / "gradle-build-2.log"
                    if code == 17:
                        self.assertEqual(
                            second.read_text(),
                            "mirror=1\nerror: terminal Android lint failure\n",
                        )
                        self.assertIn(
                            "terminal Android lint failure", result.stdout
                        )
                        self.assertEqual(result.stdout.count("retrying"), 1)
                        self.assertNotIn("429 from server", result.stdout)
                    else:
                        self.assertFalse(second.exists())
                        self.assertEqual(result.stdout, first)

    def test_ui_cli_errors_and_help_do_not_probe_kvm(self) -> None:
        for args, status in [
            (["--help"], 0),
            (["invalid"], 2),
            (["shell", "invalid"], 2),
        ]:
            result = subprocess.run(
                ["bash", str(ROOT / "tests/scripts/ui-test.sh"), *args],
                capture_output=True,
                text=True,
                check=False,
                env=dict(os.environ, DYAPP_KVM="1", DYAPP_VERBOSE="0"),
            )
            self.assertEqual(result.returncode, status, result.stdout)
            self.assertNotIn("stat:", result.stdout + result.stderr)
            if status:
                self.assertTrue(result.stdout.startswith("FAIL ui-tests:"))
            else:
                self.assertTrue(result.stdout.startswith("Usage:"))


if __name__ == "__main__":
    unittest.main()
