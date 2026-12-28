"""Exercise Docker preflight failures without building images."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]


class Preflight(unittest.TestCase):
    def test_invalid_config_service_and_options_keep_status_and_evidence(
        self,
    ) -> None:
        cases = [
            (["build", "unknown"], '{"services": {}}', 0, 2, "Unknown"),
            (["build"], "invalid-json", 0, 1, "JSONDecodeError"),
            (["build"], "passing progress", 9, 9, "error: invalid compose"),
            (["build", "--parallel"], "", 0, 2, "Unsupported"),
            (["--log-file"], "", 0, 1, "IndexError"),
        ]
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            calls = root / "called"
            docker = root / "docker"
            docker.write_text(
                "#!/bin/sh\n"
                'echo called >> "$CALLS"\n'
                'echo "$CONFIG"\n'
                "echo 'error: invalid compose' >&2\n"
                'exit "$STATUS"\n'
            )
            docker.chmod(0o755)
            for index, case in enumerate(cases):
                args, config, code, expected, cause = case
                logs = root / str(index)
                env = dict(
                    os.environ,
                    PATH=f"{root}:{os.environ['PATH']}",
                    CONFIG=config,
                    STATUS=str(code),
                    CALLS=str(calls),
                    DYAPP_CHECK_LOG_DIR=str(logs),
                )
                before = calls.read_text() if calls.exists() else ""
                result = subprocess.run(
                    [
                        sys.executable,
                        str(ROOT / "tools/scripts/docker-local.py"),
                        *args,
                    ],
                    env=env,
                    capture_output=True,
                    text=True,
                    check=False,
                )
                self.assertEqual(result.returncode, expected, result.stdout)
                self.assertTrue(
                    result.stdout.startswith("FAIL Docker configuration:")
                )
                self.assertIn(cause, result.stdout)
                self.assertIn(
                    "FIX: docs/testing/docker.md#troubleshooting",
                    result.stdout,
                )
                self.assertNotIn("passing progress", result.stdout)
                saved = list(logs.glob("docker-config-*.log"))
                self.assertEqual(len(saved), 1)
                self.assertTrue(saved[0].stat().st_size)
                if "--parallel" in args or "--log-file" in args:
                    after = calls.read_text() if calls.exists() else ""
                    self.assertEqual(before, after)

    def test_missing_docker_executable_preserves_startup_failure(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            docker = root / "docker"
            docker.write_text("#!/nonexistent/docker-interpreter\n")
            docker.chmod(0o755)
            logs = root / "logs"
            result = subprocess.run(
                [
                    sys.executable,
                    str(ROOT / "tools/scripts/docker-local.py"),
                    "build",
                ],
                capture_output=True,
                text=True,
                check=False,
                env=dict(
                    os.environ, PATH=str(root), DYAPP_CHECK_LOG_DIR=str(logs)
                ),
            )
            self.assertEqual(result.returncode, 1)
            self.assertIn("FAIL Docker configuration:", result.stdout)
            self.assertIn("FileNotFoundError", result.stdout)
            saved = list(logs.glob("docker-config-*.log"))
            self.assertEqual(len(saved), 1)
            self.assertIn("Traceback", saved[0].read_text())

    def test_build_network_env_is_forwarded_and_validated(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "Dockerfile").write_text("FROM scratch\n")
            config = json.dumps(
                {
                    "services": {
                        "app": {
                            "build": {"context": str(root)},
                            "image": "app",
                        }
                    }
                }
            )
            calls = root / "calls"
            docker = root / "docker"
            docker.write_text(
                "#!/bin/sh\n"
                'if [ "$1" = compose ]; then '
                "printf '%s\\n' \"$CONFIG\"; exit 0; fi\n"
                'printf \'%s\\n\' "$*" >> "$CALLS"\n'
            )
            docker.chmod(0o755)
            env = dict(
                os.environ,
                PATH=f"{root}:{os.environ['PATH']}",
                CONFIG=config,
                CALLS=str(calls),
                DYAPP_CHECK_LOG_DIR=str(root / "logs"),
                DYAPP_BUILD_NETWORK="host",
            )
            for cache in (None, "gha"):
                with self.subTest(cache=cache):
                    calls.write_text("")
                    env.pop("DYAPP_BUILD_CACHE", None)
                    if cache:
                        env["DYAPP_BUILD_CACHE"] = cache
                    result = subprocess.run(
                        [
                            sys.executable,
                            str(ROOT / "tools/scripts/docker-local.py"),
                            "build",
                            "app",
                        ],
                        env=env,
                        capture_output=True,
                        text=True,
                        check=False,
                    )
                    self.assertEqual(result.returncode, 0, result.stdout)
                    command = calls.read_text().splitlines()[0]
                    self.assertIn("--network host", command)
                    self.assertEqual("buildx" in command, cache == "gha")

            env["DYAPP_BUILD_NETWORK"] = "none"
            before = calls.read_text()
            result = subprocess.run(
                [
                    sys.executable,
                    str(ROOT / "tools/scripts/docker-local.py"),
                    "build",
                    "app",
                ],
                env=env,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(result.returncode, 2, result.stdout)
            self.assertIn("supports only 'host'", result.stdout)
            self.assertEqual(calls.read_text(), before)

    def test_unsupported_configuration_never_launches_a_build(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            config = {
                "services": {
                    "app": {
                        "build": {"context": ".", "network": "host"},
                        "image": "app",
                    }
                }
            }
            docker = root / "docker"
            docker.write_text("#!/bin/sh\nprintf '%s\\n' \"$CONFIG\"\n")
            docker.chmod(0o755)
            result = subprocess.run(
                [
                    sys.executable,
                    str(ROOT / "tools/scripts/docker-local.py"),
                    "build",
                    "app",
                ],
                capture_output=True,
                text=True,
                check=False,
                env=dict(
                    os.environ,
                    PATH=f"{root}:{os.environ['PATH']}",
                    CONFIG=json.dumps(config),
                    DYAPP_CHECK_LOG_DIR=str(root / "logs"),
                ),
            )
            self.assertEqual(result.returncode, 2, result.stdout)
            self.assertIn("Unsupported build configuration", result.stdout)

    def test_linux_base_copies_vendored_patch_sources(self) -> None:
        dockerfile = (ROOT / "tools/docker/Dockerfile.linux-base").read_text()
        self.assertIn("\nCOPY vendor vendor\n", dockerfile)

    def test_dyappd_copies_vendored_patch_sources(self) -> None:
        dockerfile = (ROOT / "tools/docker/Dockerfile.dyappd").read_text()
        self.assertIn("\nCOPY vendor vendor\n", dockerfile)

    def test_network_image_copies_vendored_patch_sources(self) -> None:
        dockerfile = (
            ROOT / "tests/docker/Dockerfile.network-test"
        ).read_text()
        self.assertIn("\nCOPY vendor /build-src/vendor\n", dockerfile)

    def test_linux_client_writable_copy_includes_vendored_patch_sources(
        self,
    ) -> None:
        script = (ROOT / "tools/scripts/build-deb.sh").read_text()
        self.assertIn(
            '\ncp -a Cargo.toml proto rust clients vendor "$src/"\n', script
        )


if __name__ == "__main__":
    unittest.main()
