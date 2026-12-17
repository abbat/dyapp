"""Negative controls for CI inventory, isolation and Gradle diagnostics."""

from collections.abc import Sequence
import importlib.util
import json
import os
import socket
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

from ci_pr_scope_tests import CiPrScope
from core_ci_results_tests import CoreResults

__all__ = ["CiPrScope", "CoreResults"]

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT / "tools/scripts"), str(ROOT / "tests/scripts")]

import apple_test_logs  # noqa: E402 -- path set above


class AppleLoopbackTransitions(unittest.TestCase):
    def test_only_the_latest_case_and_known_markers_are_reported(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=build) as directory:
            log = Path(directory) / "tests.log"
            report = Path(directory) / "loopback-transition.json"
            log.write_text(
                "Test Case 'first' started.\n"
                "    t = 10.00s UI_SMOKE_TRANSITION:loopback-answer:done\n"
                "Test Case 'second' started (Iteration 2 of 3).\n"
                "    t = 12.30s UI_SMOKE_TRANSITION:loopback-continue:start\n"
                "    t = 13.00s UI_SMOKE_TRANSITION:unknown:done\n"
                "    t = 15.00s UI_SMOKE_TRANSITION:"
                "loopback-continue:done secret\n"
            )
            apple_test_logs.record_loopback_transition(log, report)
            self.assertEqual(
                json.loads(report.read_text()),
                {
                    "last_transition": {
                        "operation": "loopback-continue",
                        "phase": "start",
                    },
                    "last_failed_transition": None,
                },
            )
            with log.open("a") as output:
                output.write(
                    "Test Case 'second' exceeded execution time allowance.\n"
                    "Test Case 'third' started.\n"
                )
            apple_test_logs.record_loopback_transition(log, report)
            self.assertEqual(
                json.loads(report.read_text()),
                {
                    "last_transition": None,
                    "last_failed_transition": {
                        "operation": "loopback-continue",
                        "phase": "start",
                    },
                },
            )


APPLE_LOGS_SPEC = importlib.util.spec_from_file_location(
    "apple_test_logs", ROOT / "tests/scripts/apple_test_logs.py"
)
assert APPLE_LOGS_SPEC is not None and APPLE_LOGS_SPEC.loader is not None
apple_test_logs = importlib.util.module_from_spec(APPLE_LOGS_SPEC)
APPLE_LOGS_SPEC.loader.exec_module(apple_test_logs)


class AppleTestInventory(unittest.TestCase):
    def test_termination_failure_collects_logs_without_recovery(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=build) as temporary:
            reports = Path(temporary)
            log = reports / "tests.log"
            log.write_text("Test Case '-[Test test]' failed.\n")
            with patch.object(apple_test_logs, "keep_log") as collect:
                apple_test_logs.keep_termination_failure_log(reports, "SIM")
                collect.assert_not_called()
                log.write_text(
                    "<unknown>:0: error: -[Test test] : "
                    "Failed to terminate com.dyapp.ios:5129: "
                    "Failed to terminate com.dyapp.ios:0\n"
                )
                apple_test_logs.keep_termination_failure_log(reports, "SIM")
                collect.assert_called_once()
                self.assertEqual(
                    collect.call_args.args[:3],
                    (reports, "SIM", "termination-failure.log"),
                )
                self.assertFalse(apple_test_logs.only_launch_failures(log))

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


class FinalChecks(unittest.TestCase):
    def test_kotlin_preflight_only_retries_central_failures(self) -> None:
        central = "https://repo.maven.apache.org/maven2/"
        alternate = "https://dl.google.com/dl/android/maven2/"
        cases = (
            (
                f"Could not GET {central}gson.pom\n"
                "Received status code 429 from server",
                0,
            ),
            (f"Resource missing. [HTTP GET: {central}gson.pom]", 0),
            (f"Resource missing. [HTTP HEAD: {central}gson.pom]", 0),
            (f"Resource missing. [HTTP GET: {alternate}gson.pom]", 1),
            (
                f"Downloading {central}gson.pom\nChecksum verification failed",
                1,
            ),
        )
        scratch = ROOT / "build" / "tmp"
        scratch.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=scratch) as directory:
            log = Path(directory) / "preflight.log"
            for message, expected in cases:
                with self.subTest(message=message):
                    log.write_text(message + "\n", encoding="utf-8")
                    result = subprocess.run(
                        [
                            "bash",
                            ROOT
                            / "tools/scripts/codeql-kotlin-central-retry.sh",
                            log,
                        ],
                        check=False,
                    )
                    self.assertEqual(result.returncode, expected)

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
        desktop = b"clients/desktop/ui-tests/photos.js"
        cases = [
            ([], "full"),
            ([ios], "ios"),
            ([android], "android"),
            ([ios, android], "mobile"),
            ([desktop, b"docs/testing/ui-testing.md"], "linux+macos+windows"),
            ([b"docs/testing/docker.md"], "docs"),
            ([b"clients/desktop/ui/shell.css"], "linux+macos+windows"),
            (
                [
                    b"tests/scripts/android-test-in-container.sh",
                    b"docs/testing/ui-testing.md",
                ],
                "android",
            ),
            (
                [
                    b"tests/test_macos_bundle.py",
                    b"tools/scripts/build-macos-client.py",
                ],
                "macos",
            ),
            ([b"tests/scripts/desktop-smoke.py"], "linux+macos+windows"),
            (
                [b"tests/scripts/desktop-smoke-native.py"],
                "linux+macos+windows",
            ),
            ([b"tools/scripts/desktop_contracts.py"], "linux+macos+windows"),
            ([b"clients/desktop/prototype/index.html"], "core"),
            ([b"clients/android/prototype/index.html"], "core"),
            (
                [
                    b"clients/desktop/prototype/index.html",
                    b"docs/design/review-criteria.md",
                    b"tests/scripts/check-layout.py",
                    b"tests/scripts/prototype-shots.py",
                    b"tests/test_layout.py",
                ],
                "core",
            ),
            (
                [b"tests/scripts/check-layout.py", ios],
                "ios",
            ),
            ([b"tests/scripts/check-layout.py", b"tools/unknown.py"], "full"),
            ([desktop, b"tests/scripts/other-smoke.py"], "full"),
            ([desktop, ios], "ios+linux+macos+windows"),
            ([desktop, android], "android+linux+macos+windows"),
            ([desktop, ios, android], "android+ios+linux+macos+windows"),
            ([desktop, b"clients/desktop/ui-tests-old/photos.js"], "full"),
            ([b"docs/development/pr-review.md"], "docs"),
            ([b"README.md"], "docs"),
            ([b".github/SECURITY.md"], "docs"),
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

    def test_desktop_context_menu_diff_skips_mobile(self) -> None:
        script = ROOT / "tools/scripts/ci-pr-scope.py"
        spec = importlib.util.spec_from_file_location("ci_pr_scope", script)
        assert spec is not None and spec.loader is not None
        planner = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(planner)
        paths = [
            b"clients/desktop/context_menu.rs",
            b"clients/desktop/ipc_acl_build.rs",
            b"clients/desktop/locale_commands.rs",
            b"clients/desktop/main.rs",
            b"clients/desktop/ui-tests/context_menu.rs",
            b"clients/desktop/ui-tests/identity.js",
            b"clients/desktop/ui-tests/window.rs",
            b"clients/desktop/ui/ipc.js",
            b"clients/desktop/ui/locale.js",
            b"clients/linux/Cargo.lock",
            b"clients/linux/Cargo.toml",
            b"docs/manuals/linux.md",
            b"docs/manuals/linux.ru.md",
            b"docs/security/untrusted-inputs.csv",
            b"tests/test_desktop_smoke_feature.py",
        ]
        self.assertEqual(planner.scope(paths), "linux+macos+windows")
        self.assertEqual(
            planner.auxiliary_checks(paths),
            {
                "audit",
                "javascript-typescript",
                "python",
                "python-lint",
                "rust",
                "rust-analysis",
                "sbom",
            },
        )
        self.assertEqual(planner.scope([b"clients/linux/Cargo.toml"]), "linux")
        icon_paths = [
            b"clients/desktop/tray.rs",
            b"clients/linux/icons/icon.png",
        ]
        self.assertEqual(planner.scope(icon_paths), "linux+macos+windows")
        self.assertEqual(
            planner.auxiliary_checks(icon_paths), {"rust", "rust-analysis"}
        )
        self.assertEqual(
            planner.scope([*paths, b"rust/ffi/src/lib.rs"]), "full"
        )
        self.assertEqual(
            planner.scope([*paths, b"clients/ios/DYApp/SearchView.swift"]),
            "ios+linux+macos+windows",
        )

    def test_auxiliary_scope_selects_only_known_inputs(self) -> None:
        script = ROOT / "tools/scripts/ci-pr-scope.py"
        spec = importlib.util.spec_from_file_location("ci_pr_scope", script)
        assert spec is not None and spec.loader is not None
        planner = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(planner)
        ios = b"clients/ios/Search.swift"
        android = b"clients/android/app/src/main/Search.kt"
        guard = b"tests/scripts/pr-guard.py"
        docs = b"docs/development/pr-review.md"
        for paths, expected in (
            ([docs], set()),
            ([b".github/SECURITY.md"], set()),
            ([b".github/workflows/codeql.yml"], planner.AUXILIARY_CHECKS),
            ([guard, docs], {"actions", "python", "python-lint"}),
            ([b"clients/desktop/ui/shell.css"], {"javascript-typescript"}),
            (
                [
                    b"clients/desktop/prototype/index.html",
                    b"tests/scripts/check-layout.py",
                    b"tests/scripts/prototype-shots.py",
                    b"tests/test_layout.py",
                ],
                {"javascript-typescript", "python", "python-lint"},
            ),
            (
                [
                    b"tests/test_macos_bundle.py",
                    b"tools/scripts/build-macos-client.py",
                ],
                {"python", "python-lint"},
            ),
            ([b"tests/scripts/android-test-in-container.sh"], {"kotlin"}),
            (
                [b"clients/desktop/ui/shell.css", ios],
                {"javascript-typescript", "swift"},
            ),
            (
                [
                    b"tests/scripts/desktop-smoke.py",
                    b"clients/desktop/ui-tests/chats.js",
                ],
                {"python", "python-lint", "javascript-typescript"},
            ),
            ([b"clients/desktop/ui-tests/mod.rs"], {"rust", "rust-analysis"}),
            ([b"tests/scripts/unknown-smoke.py"], planner.AUXILIARY_CHECKS),
            ([ios], {"swift"}),
            ([android], {"kotlin"}),
            (
                [ios, android, guard],
                {"swift", "kotlin", "python", "actions", "python-lint"},
            ),
            ([ios, b"rust/ffi/src/lib.rs"], planner.AUXILIARY_CHECKS),
            ([b"tools/scripts/unknown.py"], planner.AUXILIARY_CHECKS),
            ([], planner.AUXILIARY_CHECKS),
        ):
            with self.subTest(paths=paths):
                self.assertEqual(planner.auxiliary_checks(paths), expected)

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

            def check_scope(
                event: str, expected: str, actual_base: str = base
            ) -> dict[str, str]:
                output = root / "scope-output"
                output.write_text("", encoding="utf-8")
                head = git("rev-parse", "HEAD")
                candidate = git(
                    "commit-tree",
                    "HEAD^{tree}",
                    "-p",
                    actual_base,
                    "-p",
                    head,
                    "-m",
                    "Merge candidate",
                )
                git("checkout", "--quiet", "--detach", candidate)
                arguments = [
                    sys.executable,
                    "-B",
                    str(ROOT / "tools/scripts/ci-pr-scope.py"),
                ]
                environment = dict(
                    os.environ,
                    GITHUB_EVENT_NAME=event,
                    GITHUB_SHA=candidate,
                    GITHUB_OUTPUT=str(output),
                )
                try:
                    result = subprocess.run(
                        [*arguments, base, head],
                        cwd=root,
                        check=True,
                        text=True,
                        capture_output=True,
                        env=environment,
                    )
                    if event == "pull_request":
                        self.assertIn(f"base={actual_base}", result.stdout)
                        self.assertIn(f"merge={candidate}", result.stdout)
                        stale = subprocess.run(
                            [*arguments, head, base],
                            cwd=root,
                            text=True,
                            capture_output=True,
                            env=environment,
                        )
                        self.assertNotEqual(stale.returncode, 0)
                        self.assertIn(
                            "does not match the PR head", stale.stderr
                        )
                        if actual_base != base:
                            unrelated = git(
                                "commit-tree", "HEAD^{tree}", "-m", "Unrelated"
                            )
                            cases = (
                                (
                                    candidate,
                                    base,
                                    head,
                                    "does not match GITHUB_SHA",
                                ),
                                (
                                    candidate,
                                    unrelated,
                                    candidate,
                                    "not an ancestor",
                                ),
                                (
                                    head,
                                    base,
                                    head,
                                    "does not match the PR head",
                                ),
                            )
                            for (
                                checkout,
                                event_base,
                                pinned_sha,
                                error,
                            ) in cases:
                                with self.subTest(error=error):
                                    git(
                                        "checkout",
                                        "--quiet",
                                        "--detach",
                                        checkout,
                                    )
                                    invalid = subprocess.run(
                                        [*arguments, event_base, head],
                                        cwd=root,
                                        text=True,
                                        capture_output=True,
                                        env=dict(
                                            environment, GITHUB_SHA=pinned_sha
                                        ),
                                    )
                                    self.assertNotEqual(invalid.returncode, 0)
                                    self.assertIn(error, invalid.stderr)
                finally:
                    git("checkout", "--quiet", "--detach", head)
                outputs = dict(
                    line.split("=", 1)
                    for line in output.read_text(encoding="utf-8").splitlines()
                )
                self.assertEqual(outputs["scope"], expected)
                return outputs

            git("mv", "clients/ios/Search.swift", "docs/search.md")
            git("commit", "--quiet", "-m", "Move fixture")
            self.assertEqual(
                check_scope("pull_request", "ios")["swift"], "true"
            )
            git("rm", "--quiet", "docs/search.md")
            git("commit", "--quiet", "-m", "Delete Swift fixture")
            self.assertEqual(
                check_scope("pull_request", "ios")["swift"], "true"
            )

            for event in ("push", "schedule", "workflow_dispatch"):
                with self.subTest(event=event):
                    outputs = check_scope(event, "full")
                    self.assertEqual(
                        json.loads(outputs["languages"]),
                        ["rust", "python", "actions", "javascript-typescript"],
                    )
                    for name in (
                        "swift",
                        "kotlin",
                        "audit",
                        "sbom",
                        "python-lint",
                        "rust-analysis",
                        "core-quality",
                        "core-build",
                        "core-fuzz",
                        "core-mutants",
                    ):
                        self.assertEqual(outputs[name], "true")

            actual_base = git("rev-parse", "HEAD")
            # The same removal landed in base under a different commit.
            git("checkout", "--quiet", "--detach", f"{actual_base}^")
            git("cherry-pick", "--no-commit", actual_base)
            git("commit", "--quiet", "-m", "Independently delete fixture")
            (root / "docs").mkdir()
            (root / "docs" / "new.md").write_text(
                "# Docs only\n", encoding="utf-8"
            )
            git("add", "docs/new.md")
            git("commit", "--quiet", "-m", "Add docs above the advanced base")
            self.assertEqual(
                check_scope("pull_request", "docs", actual_base)["swift"],
                "false",
            )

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

    def test_repository_gate_precedes_platform_jobs(self) -> None:
        workflow = (ROOT / ".github/workflows/ci.yml").read_text()
        plan, execution = workflow.split("\n  core:\n", 1)
        self.assertIn(
            "      - name: repository and Markdown checks\n"
            "        if: github.event_name == 'pull_request'\n",
            plan,
        )
        self.assertIn("tests/scripts/check-repository.py", plan)
        for job in ("docker", "linux", "ios-build", "apple-macos", "windows"):
            with self.subTest(job=job):
                self.assertIn(f"\n  {job}:\n    needs: plan\n", execution)
        self.assertTrue(execution.startswith("    needs: plan\n"))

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
        desktop = lightweight | dict.fromkeys(
            ("core", "linux", "apple-macos", "windows"), {"result": "success"}
        )
        cases = [
            ("linux+macos+windows", desktop, 0),
            (
                "linux+macos+windows",
                desktop | {"apple-macos": {"result": "skipped"}},
                1,
            ),
            ("docs", lightweight, 0),
            ("core", dict(lightweight, core={"result": "success"}), 0),
            ("core", lightweight, 1),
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
                if results.get("plan") != {"result": "success"}:
                    self.assertIn("CI planner did not succeed", result.stdout)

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
                for locale in ("C", "ru_RU.UTF-8"):
                    with self.subTest(command=command, locale=locale):
                        result = subprocess.run(
                            command,
                            capture_output=True,
                            text=True,
                            check=False,
                            env=dict(
                                os.environ,
                                LC_ALL=locale,
                                DYAPP_CHECK_LOG_DIR=directory,
                            ),
                        )
                        self.assertEqual(result.returncode, 1, result.stdout)
                        self.assertTrue(result.stdout.startswith("FAIL "))
                        self.assertIn("Usage:", result.stdout)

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
if command == 'run' and '-d' not in args and args[-1] != 'keygen':
    sys.exit(1)
if command == 'exec' and 'sh' in args:
    sys.exit(1)
if command == 'exec' and 'status' in args:
    print('deny_entries 1')
if command == 'inspect':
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
            for mode, expected in (("ready", 0), ("missing", 1), ("error", 1)):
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


if __name__ == "__main__":
    unittest.main()
