"""Risk-based CI selection for exact inputs and conservative mixed diffs."""

import importlib.util
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location(
    "ci_pr_scope", ROOT / "tools/scripts/ci-pr-scope.py"
)
assert SPEC is not None and SPEC.loader is not None
PLANNER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(PLANNER)

RESULT_SPEC = importlib.util.spec_from_file_location(
    "ci_results", ROOT / "tests/scripts/check-ci-results.py"
)
assert RESULT_SPEC is not None and RESULT_SPEC.loader is not None
RESULTS = importlib.util.module_from_spec(RESULT_SPEC)
RESULT_SPEC.loader.exec_module(RESULTS)

QUALITY = {"quality"}
BUILD = {"quality", "build"}
PYTHON = {"python", "python-lint"}
RUST = {"rust", "rust-analysis"}
WEB = {"javascript-typescript"}

PROTOTYPE_DIFF = [
    b"clients/desktop/prototype/index.html",
    b"docs/design/review-criteria.md",
    b"tests/scripts/check-layout.py",
    b"tests/scripts/prototype-shots.py",
    b"tests/test_layout.py",
]
IOS_RUNNER = b"tests/scripts/apple-test-in-ci.py"
IOS_PRODUCT = b"clients/ios/DYApp/SearchView.swift"
ANDROID_PRODUCT = b"clients/android/app/src/main/Screen.kt"
UNKNOWN = b"tools/scripts/unclassified.sh"
HISTORICAL_DB = b"rust/bootstrap/tests/fixtures/bootstrap-v0.0.1/"


class CiPrScope(unittest.TestCase):
    def test_manual_readme_capture_selects_producers(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        for event, capture, scope in (
            ("workflow_dispatch", "true", "readme-capture"),
            ("workflow_dispatch", "false", "full"),
            ("push", "true", "full"),
        ):
            with self.subTest(event=event, capture=capture):
                with tempfile.TemporaryDirectory(dir=build) as directory:
                    output = Path(directory) / "output"
                    with patch.dict(
                        os.environ,
                        GITHUB_EVENT_NAME=event,
                        README_CAPTURE=capture,
                        GITHUB_OUTPUT=str(output),
                    ):
                        PLANNER.main()
                    result = dict(
                        line.split("=", 1)
                        for line in output.read_text().splitlines()
                    )
                self.assertEqual(result["scope"], scope)
                for name in PLANNER.CORE_JOBS:
                    self.assertEqual(
                        result[f"core-{name}"], str(scope == "full").lower()
                    )

    def test_readme_capture_requires_exact_producers(self) -> None:
        capture = dict.fromkeys(RESULTS.REQUIRED, "skipped")
        capture.update(plan="success", docker="success", linux="success")
        RESULTS.validate(capture, "readme-capture")
        with self.assertRaisesRegex(ValueError, "linux"):
            RESULTS.validate(dict(capture, linux="failure"), "readme-capture")
        with self.assertRaisesRegex(ValueError, "core"):
            RESULTS.validate(dict(capture, core="success"), "readme-capture")
        del capture["docker"]
        with self.assertRaisesRegex(ValueError, "docker"):
            RESULTS.validate(capture, "readme-capture")

    def test_audited_pr_paths_select_the_expected_jobs(self) -> None:
        fixtures = Path(__file__).with_name("ci-pr-scope-cases.jsonl")
        cases = [
            json.loads(line)
            for line in fixtures.read_text(encoding="utf-8").splitlines()
        ]
        self.assertEqual(len({entry["pr"] for entry in cases}), 41)
        for entry in cases:
            paths = [path.encode("utf-8") for path in entry["paths"]]
            expected = entry["expected"]
            with self.subTest(pr=entry["pr"], head=entry["head"]):
                self.assertEqual(PLANNER.scope(paths), expected["scope"])
                self.assertEqual(
                    PLANNER.core_jobs(paths), set(expected["core_jobs"])
                )
                self.assertEqual(
                    PLANNER.auxiliary_checks(paths), set(expected["auxiliary"])
                )

    def test_scoped_open_pr_inputs(self) -> None:
        cases: tuple[tuple[list[bytes], str, set[str], set[str]], ...] = (
            (PROTOTYPE_DIFF, "core", QUALITY, WEB | PYTHON),
            (
                [
                    b"docs/testing/ui-testing.md",
                    b"tests/scripts/prototype-shots.py",
                    b"tools/scripts/webkit2_contracts.pyi",
                ],
                "core",
                QUALITY,
                PYTHON,
            ),
            (
                [
                    b"tests/scripts/binary_policy.py",
                    b"tests/scripts/check-fast-precommit.py",
                    b"tests/scripts/pr-guard.py",
                    b"tests/test_pr_guard.py",
                ],
                "core",
                QUALITY,
                PYTHON | {"actions"},
            ),
            (
                [b"clients/android/prototype/index.html"],
                "core",
                QUALITY,
                WEB,
            ),
            (
                [
                    b"docs/development/ci-base.md",
                    b"tests/test_final_check_output.py",
                    b"tools/scripts/ci-pr-scope.py",
                ],
                "core",
                QUALITY,
                PYTHON,
            ),
            (
                [
                    b"docs/testing/ui-testing.md",
                    IOS_RUNNER,
                    b"tests/scripts/check-apple-results.py",
                    b"tests/test_test_runners.py",
                ],
                "ios",
                QUALITY,
                PYTHON,
            ),
            (
                [
                    b"docs/testing/ui-testing.md",
                    IOS_RUNNER,
                    b"tests/scripts/apple_node_readiness.py",
                    b"tests/test_test_runners.py",
                ],
                "ios",
                QUALITY,
                PYTHON,
            ),
            (
                [
                    b"rust/client/src/store/boundary_tests.rs",
                    b"rust/client/src/store/fixtures/v0.0.1.sql",
                ],
                "core",
                BUILD,
                RUST,
            ),
            (
                [
                    b"rust/bootstrap/src/storage/released_tests.rs",
                    HISTORICAL_DB + b"deny.db.sql",
                    HISTORICAL_DB + b"deny.db.sqlite",
                ],
                "core",
                BUILD,
                RUST,
            ),
            (
                [b"rust/client/src/updates/availability/tests.rs"],
                "core",
                BUILD,
                RUST,
            ),
            (
                [b".github/PULL_REQUEST_TEMPLATE.md", b"docs/README.md"],
                "docs",
                set(),
                set(),
            ),
        )
        for paths, scope, core, auxiliary in cases:
            with self.subTest(paths=paths):
                self.assertEqual(PLANNER.scope(paths), scope)
                self.assertEqual(PLANNER.core_jobs(paths), core)
                self.assertEqual(PLANNER.auxiliary_checks(paths), auxiliary)

    def test_mixed_and_unknown_inputs_keep_the_union(self) -> None:
        cases = (
            (
                [*PROTOTYPE_DIFF, IOS_RUNNER],
                "ios",
                QUALITY,
                WEB | PYTHON,
            ),
            (
                [IOS_PRODUCT, ANDROID_PRODUCT, IOS_RUNNER],
                "mobile",
                PLANNER.CORE_JOBS,
                {"swift", "kotlin"} | PYTHON,
            ),
            (
                [IOS_RUNNER, b"rust/client/src/updates/availability/tests.rs"],
                "ios",
                BUILD,
                RUST | PYTHON,
            ),
            (
                [IOS_RUNNER, b"tests/scripts/pr-guard.py"],
                "ios",
                QUALITY,
                PYTHON | {"actions"},
            ),
        )
        for paths, scope, core, auxiliary in cases:
            with self.subTest(paths=paths):
                self.assertEqual(PLANNER.scope(paths), scope)
                self.assertEqual(PLANNER.core_jobs(paths), core)
                self.assertEqual(PLANNER.auxiliary_checks(paths), auxiliary)
        for paths in (
            [],
            [IOS_RUNNER, UNKNOWN],
            [*PROTOTYPE_DIFF, b".github/workflows/ci.yml"],
            [b"rust/client/src/updates/availability.rs"],
            [b"tests/fuzz/fuzz_targets/client_replies.rs"],
            [b"rust/bootstrap/tests/fixtures/bootstrap-v0.0.2/deny.db.sql"],
        ):
            with self.subTest(paths=paths):
                self.assertEqual(PLANNER.scope(paths), "full")
                self.assertEqual(PLANNER.core_jobs(paths), PLANNER.CORE_JOBS)
                self.assertEqual(
                    PLANNER.auxiliary_checks(paths), PLANNER.AUXILIARY_CHECKS
                )
