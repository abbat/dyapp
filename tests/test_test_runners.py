"""Runner regressions; execute this module inside the dev Docker service."""

import typing


import importlib.util
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import Mock, patch

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT / "tools/scripts"), str(ROOT / "tests/scripts")]

# This test imports the runner from the path added above.
import apple_test_logs  # noqa: E402 -- path set above
from capture import Capture  # noqa: E402 -- path set above

if typing.TYPE_CHECKING:
    import fixture_contracts as fc


class AppleTestInventory(unittest.TestCase):
    def test_inventory_retries_before_publishing_results(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        slow = subprocess.TimeoutExpired("xcresulttool", 30)
        with (
            tempfile.TemporaryDirectory(dir=build) as temporary,
            patch.object(
                subprocess,
                "check_output",
                side_effect=[slow, '{"testNodes": []}'],
            ) as export,
            patch.object(
                apple_test_logs, "export_failure_attachments"
            ) as attachments,
        ):
            reports = Path(temporary)
            bundle = reports / "ios.xcresult"
            apple_test_logs.record_test_inventory(reports, bundle)
            self.assertEqual(
                (reports / "tests.json").read_text(), '{"testNodes": []}'
            )
        self.assertEqual(
            [item.kwargs["timeout"] for item in export.call_args_list],
            [30, 90],
        )
        self.assertEqual(
            export.call_args_list[0].args, export.call_args_list[1].args
        )
        attachments.assert_called_once_with(reports, bundle)

    def test_inventory_timeout_never_publishes_partial_results(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        timeouts = [
            subprocess.TimeoutExpired("xcresulttool", seconds, output=b"{")
            for seconds in (30, 90)
        ]
        with (
            tempfile.TemporaryDirectory(dir=build) as temporary,
            patch.object(subprocess, "check_output", side_effect=timeouts),
            patch.object(
                apple_test_logs, "export_failure_attachments"
            ) as attachments,
        ):
            reports = Path(temporary)
            with self.assertRaises(subprocess.TimeoutExpired) as failure:
                apple_test_logs.record_test_inventory(
                    reports, reports / "ios.xcresult"
                )
            self.assertEqual(failure.exception.timeout, 90)
            self.assertFalse((reports / "tests.json").exists())
            attachments.assert_not_called()


class Captures(unittest.TestCase):
    def test_keeps_head_and_tail_with_marker(self) -> None:
        captured = Capture(head=4, tail=4)
        for chunk in (b"ab", b"cdef", b"ghij"):
            captured.write(chunk)
        self.assertEqual(
            captured.getvalue(), b"abcd\n[... 2 bytes truncated ...]\nghij"
        )
        self.assertEqual(captured.since(7), b"hij")
        self.assertEqual(captured.since(0), b"ghij")
        small = Capture(head=4, tail=4)
        small.write(b"abcdef")
        self.assertEqual(small.getvalue(), b"abcdef")
        self.assertEqual(small.since(3), b"def")

    def test_pipe_copies_child_output(self) -> None:
        captured = Capture()
        output, drain = captured.pipe()
        subprocess.run(
            ["sh", "-c", "echo out; echo err >&2"],
            stdout=output,
            stderr=subprocess.STDOUT,
            check=True,
        )
        os.close(output)
        drain.join(timeout=10)
        self.assertEqual(captured.getvalue(), b"out\nerr\n")


class AppleSearchInventory(unittest.TestCase):
    def test_apple_search_requires_named_passing_cases(self) -> None:
        spec = importlib.util.spec_from_file_location(
            "apple_results", ROOT / "tests/scripts/check-apple-results.py"
        )
        assert spec is not None and spec.loader is not None
        apple = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(apple)
        cases = [
            {
                "nodeType": "Test Case",
                "nodeIdentifier": f"SearchUITests/{name}()",
                "result": "Passed",
            }
            for name in apple.SEARCH_SCENARIOS
        ]
        apple.validate_search_inventory({"testNodes": [{"children": cases}]})
        missing = cases[-1]["nodeIdentifier"]
        wrong_suite = missing.replace("SearchUITests", "Other")
        for replacement in [
            [],
            [{**cases[-1], "nodeIdentifier": wrong_suite}],
            [{**cases[-1], "nodeType": "Repetition"}],
            [{**cases[-1], "result": "Failed"}],
        ]:
            with (
                self.subTest(replacement=replacement),
                self.assertRaisesRegex(
                    ValueError, "Missing passing iOS search scenarios"
                ),
            ):
                apple.validate_search_inventory(
                    {"testNodes": [{"children": cases[:-1] + replacement}]}
                )

    def test_apple_search_rejects_missing_tree(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=build) as directory:
            summary = Path(directory) / "summary.json"
            summary.write_text(
                json.dumps(
                    {
                        "totalTestCount": 3,
                        "passedTests": 3,
                        "failedTests": 0,
                        "skippedTests": 0,
                        "result": "Passed",
                    }
                )
            )
            result = subprocess.run(
                [
                    sys.executable,
                    "-B",
                    str(ROOT / "tests/scripts/check-apple-results.py"),
                    "--raw",
                    str(summary),
                    "--search",
                ],
                capture_output=True,
                text=True,
                check=False,
                timeout=30,
            )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("tests.json", result.stderr)


class Runners(unittest.TestCase):
    def setUp(self) -> None:
        Path("build/tmp").mkdir(parents=True, exist_ok=True)

    def run_script(
        self,
        script: "str",
        command: "str",
        failing_service: str = "",
        verbose: str = "0",
    ) -> "tuple[subprocess.CompletedProcess[str], str]":
        with tempfile.TemporaryDirectory(dir="build/tmp") as directory:
            docker = Path(directory) / "docker"
            log = Path(directory) / "calls"
            docker.write_text(
                "#!/bin/bash\n"
                'printf "%s\\n" "$*" >> "$CALL_LOG"\n'
                'printf "fake stdout\\n"; printf "fake stderr\\n" >&2\n'
                'if [[ $* == *"--no-build"* ]]; then exit 1; fi\n'
                'if [[ -n $FAIL_SERVICE && $* == *"$FAIL_SERVICE"* ]]; '
                "then exit 23; fi\n"
            )
            docker.chmod(0o755)
            result = subprocess.run(
                ["bash", str(ROOT / "tests/scripts" / script), command],
                env={
                    **os.environ,
                    "PATH": f"{directory}:{os.environ['PATH']}",
                    "CALL_LOG": str(log),
                    "FAIL_SERVICE": failing_service,
                    "DYAPP_RUST_CACHE": "0",
                    "DYAPP_VERBOSE": verbose,
                },
                capture_output=True,
                text=True,
                check=False,
            )
            return result, log.read_text() if log.exists() else ""

    def test_ui_all_requires_each_suite(self) -> None:
        for service in (
            "android-build",
            "android-unit-test",
            "android-emulator-test",
            "android-permission-test",
            "linux-test",
        ):
            with self.subTest(service=service):
                result, _ = self.run_script("ui-test.sh", "all", service)
                self.assertEqual(result.returncode, 23)
                self.assertNotIn("inventory passed", result.stdout)

    def test_dev_failure_propagates(self) -> None:
        for command, service in (
            ("test", "dev"),
            ("quality", "quality"),
            ("coverage", "coverage"),
            ("security", "security"),
        ):
            with self.subTest(command=command):
                result, _ = self.run_script("docker-test.sh", command, service)
                self.assertEqual(result.returncode, 23)

    def test_ui_success_runs_all_without_build_or_host_gui(self) -> None:
        result, calls = self.run_script("ui-test.sh", "all")
        self.assertEqual(result.returncode, 0, result.stderr)
        runs = [line for line in calls.splitlines() if " run " in line]
        self.assertEqual(len(runs), 5)
        for service in (
            "android-build",
            "android-unit-test",
            "android-emulator-test",
            "android-permission-test",
            "linux-test",
        ):
            self.assertIn(
                f"--profile all run --no-TTY --pull never {service}", calls
            )
        # The app build runs in a container; no image is built.
        self.assertNotRegex(calls, r"(^|\s)build(\s|$)")
        self.assertNotIn("linux-gui", calls)

    def test_failure_prints_captured_output(self) -> None:
        result, calls = self.run_script("docker-test.sh", "test")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, "OK docker-tests\n")
        self.assertEqual(result.stderr, "")
        self.assertIn("run --no-TTY", calls)
        failed, _ = self.run_script("docker-test.sh", "test", "dev")
        self.assertEqual(failed.returncode, 23)
        self.assertTrue(failed.stdout.startswith("FAIL Docker Compose test:"))
        self.assertIn(
            "FIX: docs/testing/docker.md#troubleshooting", failed.stdout
        )
        self.assertIn("DETAILS:\n", failed.stdout)
        self.assertIn(": raw captured output", failed.stdout)
        self.assertNotIn("fake stdout", failed.stdout)
        self.assertEqual(failed.stderr, "")
        self.assertEqual(failed.stdout.count("\nFIX:"), 1)
        self.assertEqual(
            sum(
                line.startswith("FAIL ") for line in failed.stdout.splitlines()
            ),
            1,
        )

    def test_verbose_and_interactive_shells_stream_output(self) -> None:
        for script, command, verbose in (
            ("docker-test.sh", "test", "1"),
            ("docker-test.sh", "shell", "0"),
            ("ui-test.sh", "shell", "0"),
        ):
            with self.subTest(script=script, command=command):
                result, calls = self.run_script(
                    script, command, verbose=verbose
                )
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn("fake stdout", result.stdout)
                self.assertIn("fake stderr", result.stderr)
                self.assertNotIn("; log: ", result.stdout)
                self.assertNotIn("--no-TTY", calls)

    def test_cleanup_failure_and_interrupt_preserve_status_and_output(
        self,
    ) -> None:
        spec = importlib.util.spec_from_file_location(
            "docker_local", ROOT / "tools/scripts/docker-local.py"
        )
        assert spec is not None and spec.loader is not None, (
            "Python source loader is unavailable"
        )
        runner = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(runner)
        for run_status, stop_status, expected in (
            (0, 19, 19),
            (23, 19, 23),
            (130, 0, 130),
        ):
            with self.subTest(run_status=run_status):

                def execute(
                    command: "typing.Sequence[str]",
                    **kwargs: "typing.Unpack[fc.ProcessOptions]",
                ) -> "subprocess.CompletedProcess[bytes]":
                    os.write(kwargs["stdout"], (command[0] + "\n").encode())
                    if command == ["run"] and run_status == 130:
                        raise KeyboardInterrupt
                    return subprocess.CompletedProcess(
                        command,
                        run_status if command == ["run"] else stop_status,
                    )

                out, error = io.StringIO(), io.StringIO()
                with (
                    patch.object(
                        runner.subprocess, "run", side_effect=execute
                    ),
                    patch.object(runner.sys, "stdout", out),
                    patch.object(runner.sys, "stderr", error),
                    patch.dict(os.environ, {"GITHUB_ACTIONS": ""}),
                ):
                    self.assertEqual(
                        runner.run_logged(["run"], {}, "stage", ["stop"]),
                        expected,
                    )
                self.assertTrue(out.getvalue().startswith("FAIL stage:"))
                self.assertIn(": raw captured output", out.getvalue())
                self.assertNotIn("\nrun\n", out.getvalue())
                self.assertEqual(error.getvalue(), "")

    def test_log_file_gets_a_full_copy(self) -> None:
        spec = importlib.util.spec_from_file_location(
            "docker_local", ROOT / "tools/scripts/docker-local.py"
        )
        assert spec is not None and spec.loader is not None, (
            "Python source loader is unavailable"
        )
        runner = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(runner)
        with tempfile.TemporaryDirectory(dir="build/tmp") as directory:
            log = Path(directory, "output.log")
            out = io.StringIO()
            with patch.object(runner.sys, "stdout", out):
                self.assertEqual(
                    runner.run_logged(
                        ["echo", "hello"], {}, "stage", log_file=log
                    ),
                    0,
                )
            self.assertEqual(out.getvalue(), "OK stage\n")
            self.assertEqual(log.read_text(), "hello\n")

    def test_nested_failure_keeps_details_without_cleanup_progress(
        self,
    ) -> None:
        spec = importlib.util.spec_from_file_location(
            "docker_local", ROOT / "tools/scripts/docker-local.py"
        )
        assert spec is not None and spec.loader is not None, (
            "Python source loader is unavailable"
        )
        runner = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(runner)
        command = [
            sys.executable,
            "-c",
            (
                "print('passing progress\\nFAIL inner: assertion\\n"
                "FIX: docs/testing/docker.md#troubleshooting\\nDETAILS:\\n"
                "expected 3, got 2\\ninner.log: raw captured output'); "
                "raise SystemExit(17)"
            ),
        ]
        out = io.StringIO()
        with patch.object(runner.sys, "stdout", out):
            status = runner.run_logged(
                command, {}, "outer", ["echo", "cleanup progress"]
            )
        self.assertEqual(status, 17)
        self.assertIn("expected 3, got 2", out.getvalue())
        self.assertNotIn("passing progress", out.getvalue())
        self.assertNotIn("cleanup progress", out.getvalue())

    def test_unknown_large_failure_retains_full_log_and_signal_status(
        self,
    ) -> None:
        spec = importlib.util.spec_from_file_location(
            "docker_local", ROOT / "tools/scripts/docker-local.py"
        )
        assert spec is not None and spec.loader is not None, (
            "Python source loader is unavailable"
        )
        runner = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(runner)
        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory) / "full.log"
            command = [
                sys.executable,
                "-c",
                (
                    "import sys; print('passing progress' * 30000); "
                    "sys.exit(27)"
                ),
            ]
            out = io.StringIO()
            with patch.object(runner.sys, "stdout", out):
                self.assertEqual(
                    runner.run_logged(command, {}, "large", log_file=log), 27
                )
            self.assertNotIn("passing progress", out.getvalue())
            self.assertIn(str(log), out.getvalue())
            self.assertGreater(log.stat().st_size, 400000)
            out = io.StringIO()
            with patch.object(runner.sys, "stdout", out):
                self.assertEqual(
                    runner.run_logged(
                        ["sh", "-c", "kill -TERM $$"],
                        {},
                        "signal",
                        log_file=log,
                    ),
                    143,
                )
            self.assertIn("terminated by signal 15", out.getvalue())

    def test_node_restarts_append_logs_and_verbose_inherits_streams(
        self,
    ) -> None:
        spec = importlib.util.spec_from_file_location(
            "network_test", ROOT / "tests/scripts/network-test.py"
        )
        assert spec is not None and spec.loader is not None, (
            "Python source loader is unavailable"
        )
        network = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(network)
        environment = {"DYAPPD_STORAGE_DIR": "/storage/7071"}

        def spawn(
            command: "typing.Sequence[str]",
            **kwargs: "typing.Unpack[fc.ProcessOptions]",
        ) -> None:
            os.write(kwargs["stdout"], b"node output\n")
            self.assertEqual(kwargs["stderr"], subprocess.STDOUT)

        with patch.object(network.subprocess, "Popen", side_effect=spawn):
            network.start_node("/bin", environment)
            network.start_node("/bin", environment)
        for drain in network.DRAINS:
            drain.join(timeout=10)
        self.assertEqual(network.LOGS["7071"].getvalue(), b"node output\n" * 2)
        with patch.object(network.subprocess, "Popen") as invoke:
            network.start_node("/bin", {**environment, "DYAPP_VERBOSE": "1"})
        self.assertNotIn("stdout", invoke.call_args.kwargs)
        self.assertNotIn("stderr", invoke.call_args.kwargs)

    def test_local_node_failure_prints_retained_diagnostics(self) -> None:
        spec = importlib.util.spec_from_file_location(
            "network_test", ROOT / "tests/scripts/network-test.py"
        )
        assert spec is not None and spec.loader is not None, (
            "Python source loader is unavailable"
        )
        network = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(network)

        process = Mock()

        def spawn(
            command: "typing.Sequence[str]",
            **kwargs: "typing.Unpack[fc.ProcessOptions]",
        ) -> "Mock":
            os.write(kwargs["stdout"], b"node startup failed\n")
            return process

        out = io.StringIO()
        with (
            patch.object(network.subprocess, "run"),
            patch.object(network.subprocess, "Popen", side_effect=spawn),
            patch.object(network, "healthy", return_value=False),
            patch.object(network.time, "sleep"),
            patch.object(network.sys, "stdout", out),
            patch.dict(os.environ, {"DYAPP_VERBOSE": "0"}),
        ):
            with self.assertRaisesRegex(RuntimeError, "Node did not start"):
                network.local("/bin")
        self.assertIn(
            "--- node 7071 ---\nnode startup failed\n", out.getvalue()
        )
        process.terminate.assert_called_once()
        process.wait.assert_called_once()

    def test_local_docker_runs_serialize(self) -> None:
        with tempfile.TemporaryDirectory(dir="build/tmp") as directory:
            docker = Path(directory) / "docker"
            log = Path(directory) / "concurrency"
            docker.write_text(
                "#!/usr/bin/python3\n"
                "import os,time\n"
                'with open(os.environ["CALL_LOG"], "a") as out:\n'
                ' out.write("start\\n"); out.flush()\n'
                ' time.sleep(0.2); out.write("end\\n")\n'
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
            first = subprocess.Popen(arguments, env=environment)
            second = subprocess.Popen(arguments, env=environment)
            self.assertEqual(first.wait(timeout=10), 0)
            self.assertEqual(second.wait(timeout=10), 0)
            self.assertEqual(
                log.read_text().splitlines(), ["start", "end"] * 4
            )

    def test_bind_directories_come_from_the_compose_files(self) -> None:
        spec = importlib.util.spec_from_file_location(
            "docker_local", ROOT / "tools/scripts/docker-local.py"
        )
        assert spec is not None and spec.loader is not None, (
            "Python source loader is unavailable"
        )
        runner = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(runner)
        made = []
        with (
            patch.object(
                runner.Path, "mkdir", lambda path, **_: made.append(path)
            ),
            patch.object(runner.Path, "chmod"),
        ):
            runner.make_bind_directories(
                [
                    "-f",
                    "tests/docker/compose.ui.yml",
                    "--profile",
                    "all",
                    "run",
                ]
            )
        self.assertIn(ROOT / "build/linux-reports", made)
        self.assertIn(ROOT / "build/ux-research/current", made)
        self.assertNotIn(ROOT / "build/workspace", made)

    def test_worktree_mounts_common_git_metadata(self) -> None:
        spec = importlib.util.spec_from_file_location(
            "docker_local", ROOT / "tools/scripts/docker-local.py"
        )
        assert spec is not None and spec.loader is not None
        runner = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(runner)
        with tempfile.TemporaryDirectory(dir="build/tmp") as directory:
            root = Path(directory) / "worktree"
            root.mkdir()
            main = Path(directory).resolve() / "main"
            gitdir = main / ".git" / "worktrees" / "topic"
            gitdir.mkdir(parents=True)
            (root / ".git").write_text(f"gitdir: {gitdir}\n")
            selected = {"dev", "quality", "coverage", "security"}
            text = runner.runtime_mount_override(root, selected)
            self.assertIsNotNone(text)
            common = str(gitdir.parent.parent)
            services = json.loads(text)["services"]
            self.assertEqual(set(services), selected)
            for service in services.values():
                (mount,) = service["volumes"]
                self.assertEqual(mount["source"], common)
                self.assertEqual(mount["target"], common)
                self.assertTrue(mount["read_only"])
            (root / "base.yml").write_text("services:\n  dev:\n")
            with runner.worktree_arguments(
                root, ["-f", "base.yml", "run"], Path(directory)
            ) as arguments:
                self.assertEqual(arguments[:2], ["-f", "base.yml"])
                self.assertEqual(arguments[-1], "run")
                override = Path(arguments[-2])
                self.assertTrue(override.exists())
            self.assertFalse(override.exists())
            compose = root / "tests/docker/compose.dev.yml"
            compose.parent.mkdir(parents=True)
            compose.write_text(
                "services:\n  dev:\n    volumes:\n"
                "      - ../../build/workspace:/workspace/build\n"
            )
            runner.make_bind_directories(
                ["-f", "tests/docker/compose.dev.yml"], root=root
            )
            self.assertTrue((root / "build/workspace").is_dir())
            self.assertIsNone(runner.runtime_mount_override(root, set()))
            regular = Path(directory) / "regular"
            regular.mkdir()
            self.assertIsNone(runner.runtime_mount_override(regular, {"dev"}))

    def test_cargo_git_cache_mount_requires_explicit_override(self) -> None:
        spec = importlib.util.spec_from_file_location(
            "docker_local", ROOT / "tools/scripts/docker-local.py"
        )
        assert spec is not None and spec.loader is not None
        runner = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(runner)
        base = ROOT / "tests/docker/compose.dev.yml"
        self.assertNotIn("/usr/local/cargo/git", base.read_text())
        with tempfile.TemporaryDirectory(dir="build/tmp") as directory:
            root = Path(directory).resolve()
            cache = root / "git-cache"
            cache.mkdir()
            (cache / "marker").touch()
            text = runner.runtime_mount_override(
                root, {"quality", "deb-test"}, cache.name
            )
            self.assertIsNotNone(text)
            self.assertEqual(
                json.loads(text),
                {
                    "services": {
                        "quality": {
                            "volumes": [
                                {
                                    "type": "bind",
                                    "source": str(cache),
                                    "target": "/usr/local/cargo/git",
                                    "bind": {"create_host_path": False},
                                }
                            ]
                        }
                    }
                },
            )

    def test_image_builds_have_cpu_quota_and_stop_on_failure(self) -> None:
        spec = importlib.util.spec_from_file_location(
            "docker_local", ROOT / "tools/scripts/docker-local.py"
        )
        assert spec is not None and spec.loader is not None, (
            "Python source loader is unavailable"
        )
        runner = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(runner)
        services = {
            name: {
                "image": f"test:{name}",
                "build": {"context": "/context", "dockerfile": "Dockerfile"},
            }
            for name in ("first", "second")
        }
        config = subprocess.CompletedProcess(
            [], 0, stdout=json.dumps({"services": services})
        )
        for status in (0, 23):
            with self.subTest(status=status):
                log = b"build log\n"

                def execute(
                    command: "typing.Sequence[str]",
                    **kwargs: "typing.Unpack[fc.ProcessOptions]",
                ) -> "fc.ProcessResult":
                    if command[1] in ("compose", "image"):
                        return config
                    os.write(kwargs["stdout"], log)
                    return subprocess.CompletedProcess([], status)

                output = io.TextIOWrapper(io.BytesIO())
                with (
                    patch.object(
                        runner.subprocess, "run", side_effect=execute
                    ) as invoke,
                    patch.object(runner.sys, "stdout", output),
                    patch.object(runner.sys, "stderr", io.StringIO()),
                    patch.dict(os.environ, {"GITHUB_ACTIONS": ""}),
                ):
                    self.assertEqual(
                        runner.build_images(
                            ["--profile", "build", "build", "first", "second"],
                            {},
                        ),
                        status,
                    )
                output.flush()
                printed = output.buffer.getvalue().decode()
                if status == 0:
                    self.assertEqual(
                        printed, "OK test:first\nOK test:second\n"
                    )
                else:
                    self.assertTrue(printed.startswith("FAIL test:first:"))
                    self.assertNotIn(log.decode(), printed)
                    self.assertIn(": raw captured output", printed)
                builds = [
                    call
                    for call in invoke.call_args_list
                    if call.args[0][1] == "build"
                ]
                self.assertEqual(len(builds), 2 if status == 0 else 1)
                prunes = [
                    call.args[0]
                    for call in invoke.call_args_list
                    if call.args[0][1] == "image"
                ]
                self.assertEqual(
                    prunes,
                    [
                        [
                            "docker",
                            "image",
                            "prune",
                            "-f",
                            "--filter",
                            "label=dyapp.local",
                        ]
                    ]
                    if status == 0
                    else [],
                )
                for call in builds:
                    command = call.args[0]
                    self.assertEqual(command[:2], ["docker", "build"])
                    quota = str(runner.CPUS * 100000)
                    for flag, value in (
                        ("--cpu-quota", quota),
                        ("--cpu-period", "100000"),
                    ):
                        self.assertEqual(
                            command[command.index(flag) + 1], value
                        )
                    self.assertEqual(
                        call.kwargs["env"]["DOCKER_BUILDKIT"], "0"
                    )

    def test_ci_cache_uses_buildkit_except_on_local_base_images(self) -> None:
        spec = importlib.util.spec_from_file_location(
            "docker_local", ROOT / "tools/scripts/docker-local.py"
        )
        assert spec is not None and spec.loader is not None, (
            "Python source loader is unavailable"
        )
        runner = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(runner)
        with tempfile.TemporaryDirectory() as directory:
            for name, base in (("remote", "debian"), ("local", "dyapp:dev")):
                Path(directory, name).write_text(f"FROM {base}\n")
            services = {
                name: {
                    "image": f"test:{name}",
                    "build": {"context": directory, "dockerfile": name},
                }
                for name in ("remote", "local")
            }
            config = subprocess.CompletedProcess(
                [], 0, stdout=json.dumps({"services": services})
            )
            with (
                patch.object(runner.subprocess, "run", return_value=config),
                patch.object(runner, "run_logged", return_value=0) as invoke,
            ):
                self.assertEqual(
                    runner.build_images(
                        ["build"],
                        {
                            "DYAPP_BUILD_CACHE": "gha",
                            "GITHUB_REF": "refs/heads/main",
                        },
                    ),
                    0,
                )
                self.assertEqual(
                    runner.build_images(
                        ["build"],
                        {
                            "DYAPP_BUILD_CACHE": "gha",
                            "GITHUB_REF": "refs/heads/feature",
                        },
                    ),
                    0,
                )
        remote, local, pull, _ = (
            call.args[0] for call in invoke.call_args_list
        )
        self.assertEqual(remote[:3], ["docker", "buildx", "build"])
        self.assertIn("type=gha,scope=test-remote", remote)
        self.assertIn("--cache-to", remote)
        self.assertEqual(local[:2], ["docker", "build"])
        self.assertIn("--cache-from", pull)
        self.assertNotIn("--cache-to", pull)

    def test_desktop_signed_profile_payload(self) -> None:
        spec = importlib.util.spec_from_file_location(
            "desktop_smoke", ROOT / "tests/scripts/desktop-smoke.py"
        )
        assert spec is not None and spec.loader is not None, (
            "Python source loader is unavailable"
        )
        desktop = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(desktop)
        payload = bytes(range(128))
        record = b"".join(
            (
                b"\x0a\x20",
                b"k" * 32,
                b"\x12\x80\x01",
                payload,
                b"\x1a\x40",
                b"s" * 64,
            )
        )
        self.assertEqual(desktop.signed_profile_payload(record.hex()), payload)
        with self.assertRaisesRegex(RuntimeError, "invalid signed profile"):
            desktop.signed_profile_payload(record[:-1].hex())

    def test_windows_ui_report_does_not_require_container_hostname(
        self,
    ) -> None:
        spec = importlib.util.spec_from_file_location(
            "desktop_smoke", ROOT / "tests/scripts/desktop-smoke.py"
        )
        assert spec is not None and spec.loader is not None, (
            "Python source loader is unavailable"
        )
        desktop = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(desktop)

        def outcome(
            arguments: list[str], **_options: object
        ) -> subprocess.CompletedProcess[str]:
            broken = (
                "--break-ui" in arguments
                or "--ui-test-step=unknown" in arguments
            )
            marker = "UI_SMOKE_FAIL" if broken else "UI_SMOKE_PASS:" + "0" * 64
            return subprocess.CompletedProcess(
                arguments, int(broken), marker, ""
            )

        report_root = ROOT / "build"
        report_root.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(
            dir=report_root, prefix="windows-ui-report-"
        ) as directory:
            environment = {"RUNNER_TEMP": directory}
            with patch.dict(os.environ, environment, clear=True):
                with patch.object(
                    desktop, "run", side_effect=outcome
                ) as invocations:
                    desktop.smoke("windows.exe", flows=False)
            report = json.loads(
                (Path(directory) / "desktop-ui-results.json").read_text()
            )
            self.assertEqual(len(report), invocations.call_count)
            self.assertTrue(all(case["passed"] for case in report))
            self.assertLessEqual(
                {"hidden-ready-rejected", "unknown-step-rejected"},
                {case["case"] for case in report},
            )

    def test_desktop_sticker_exchange_reports_both_peer_failures(self) -> None:
        spec = importlib.util.spec_from_file_location(
            "desktop_smoke", ROOT / "tests/scripts/desktop-smoke.py"
        )
        assert spec is not None and spec.loader is not None
        desktop = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(desktop)

        def failed(name: str, *args: object, **kwargs: object) -> str:
            raise RuntimeError(name)

        with self.assertRaises(RuntimeError) as caught:
            desktop.native.sticker_exchange(
                Mock(side_effect=failed),
                ("sender", "recipient-id"),
                ("recipient", "sender-id"),
                [],
            )
        self.assertEqual(
            str(caught.exception).splitlines(),
            [
                "Sticker sender failed: peers-sticker-answer",
                "Sticker recipient failed: peers-sticker-save-reply",
            ],
        )

    def test_desktop_timeout_kills_helpers_holding_stdout(self) -> None:
        spec = importlib.util.spec_from_file_location(
            "desktop_smoke", ROOT / "tests/scripts/desktop-smoke.py"
        )
        assert spec is not None and spec.loader is not None, (
            "Python source loader is unavailable"
        )
        desktop = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(desktop)
        # The second helper leaves the process group, like a bwrap sandbox.
        hang = ["sh", "-c", "sleep 300 & setsid sleep 30 & sleep 300"]
        started = time.monotonic()
        with patch("sys.stdout", io.StringIO()):
            with self.assertRaisesRegex(RuntimeError, "timed out"):
                desktop.run(hang, timeout=1)
        self.assertLess(time.monotonic() - started, 15)

    def test_desktop_report_includes_the_case_that_times_out(self) -> None:
        spec = importlib.util.spec_from_file_location(
            "desktop_smoke", ROOT / "tests/scripts/desktop-smoke.py"
        )
        assert spec is not None and spec.loader is not None
        desktop = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(desktop)

        with tempfile.TemporaryDirectory(dir=ROOT / "build") as directory:
            with (
                patch.dict(os.environ, {"RUNNER_TEMP": directory}),
                patch.object(desktop, "unlock_keyring"),
                patch.object(
                    desktop.DesktopSmoke,
                    "exercise",
                    autospec=True,
                    side_effect=lambda suite, _flows: suite.case(
                        "native-timeout", [], "profile"
                    ),
                ),
                patch.object(
                    desktop,
                    "run",
                    side_effect=desktop.native.CaseTimeout(
                        "timed out",
                        "UI_SMOKE_TRANSITION:sticker-import:done\n"
                        "UI_SMOKE_TRANSITION:flood-accept:start\n"
                        "UI_SMOKE_TRANSITION:flood-receive:error:payload\n"
                        "UI_SMOKE_TRANSITION:private-label:start\n",
                    ),
                ),
                self.assertRaisesRegex(RuntimeError, "timed out"),
            ):
                desktop.smoke("client")
            report = Path(directory) / "desktop-ui-results.json"
            data = json.loads(report.read_text())
            self.assertEqual(
                data,
                [
                    {
                        "case": "native-timeout",
                        "exit": None,
                        "passed": False,
                        "duration_ms": data[0]["duration_ms"],
                        "last_transition": {
                            "operation": "flood-accept",
                            "phase": "start",
                        },
                    }
                ],
            )
            self.assertIsInstance(data[0]["duration_ms"], int)
            self.assertGreaterEqual(data[0]["duration_ms"], 0)

    def test_unknown_command_is_failure(self) -> None:
        for script in (
            "ui-test.sh",
            "docker-test.sh",
            "check-quality.sh",
            "image-test.sh",
        ):
            result, calls = self.run_script(script, "invalid")
            self.assertEqual(result.returncode, 2)
            self.assertEqual(calls, "")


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
