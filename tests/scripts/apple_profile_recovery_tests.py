"""Deterministic Profile recovery and localized evidence contracts."""

import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
import time

from apple_profile_inventory import PROFILE_IDS
import apple_profile_recovery as RECOVERY
import apple_test_logs as LOGS


ROOT = Path(__file__).resolve().parents[2]
EN = "ProfileUITests/testPublishedProfileEvidenceInEnglish()"
RU = "ProfileUITests/testPublishedProfileEvidenceInRussian()"
BROKEN = "ProfileUITests/testEmptySavedDraftPreviewPointsBackToTheEditor()"
RUNNER_EXIT = (
    "DYAppUITests-Runner Early unexpected exit, operation never finished "
    "bootstrapping: signal kill before starting test execution\n"
)


def case_start(name: str) -> str:
    method = name.split("/")[1].removesuffix("()")
    return f"Test Case '-[DYAppUITests.ProfileUITests {method}]' started.\n"


def first_log() -> str:
    return (
        case_start(EN)
        + case_start(BROKEN)
        + "<unknown>:0: error: -[DYAppUITests.ProfileUITests "
        "testEmptySavedDraftPreviewPointsBackToTheEditor] : Failed to get "
        "background assertion for target app with pid 5916: "
        "Timed out while acquiring background assertion.\n"
    )


def inventory(reports: Path, results: dict[str, str]) -> None:
    nodes = [
        {"nodeType": "Test Case", "nodeIdentifier": name, "result": result}
        for name, result in results.items()
    ]
    (reports / "tests.json").write_text(json.dumps({"testNodes": nodes}))


def summary(reports: Path, results: dict[str, str]) -> list[str]:
    statuses = list(results.values())
    (reports / "summary.json").write_text(
        json.dumps(
            {
                "result": "Failed" if "Failed" in statuses else "Passed",
                "totalTestCount": len(statuses),
                "passedTests": statuses.count("Passed"),
                "failedTests": statuses.count("Failed"),
                "skippedTests": statuses.count("Skipped"),
            }
        )
    )
    return []


class AppleProfileRecovery(unittest.TestCase):
    def setUp(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        self.reports = Path(self.enterContext(TemporaryDirectory(dir=build)))
        self.bundle = self.reports / "ios.xcresult"
        self.first = self.reports / "launch-recovery"
        self.command = ["xcodebuild", RECOVERY.PROFILE_SELECTOR, "test"]
        self.passed = {EN}
        self.first_results = {EN: "Passed", BROKEN: "Failed"}
        self.first_log = first_log()
        self.retry_log = ""
        self.retry_results = dict.fromkeys(PROFILE_IDS - self.passed, "Passed")
        self.invoke = self.enterContext(
            patch.object(RECOVERY, "run", side_effect=self.run_attempt)
        )
        self.reboot = self.enterContext(
            patch.object(RECOVERY, "reboot_simulator")
        )
        self.enterContext(patch.object(LOGS, "keep_launch_failure_log"))
        self.enterContext(
            patch.object(
                RECOVERY,
                "record_test_inventory",
                side_effect=self.record_inventory,
            )
        )
        self.enterContext(
            patch.object(
                RECOVERY,
                "read_failed_test_summary",
                side_effect=lambda _bundle, reports: summary(
                    reports,
                    self.first_results
                    if reports == self.first
                    else self.retry_results,
                ),
            )
        )
        self.clock = self.enterContext(
            patch.object(time, "time", side_effect=[1000, 3625.644])
        )

    def run_attempt(
        self, command: list[str], log: Path, *, timeout: float
    ) -> None:
        if RECOVERY.PROFILE_SELECTOR in command:
            log.write_text(self.first_log)
            if self.first_results:
                self.bundle.mkdir()
            raise RuntimeError("initial xcodebuild failed")
        log.write_text(self.retry_log)
        self.bundle.mkdir()

    def record_inventory(self, reports: Path, bundle: Path) -> None:
        self.assertTrue(bundle.is_dir())
        results = (
            self.first_results if reports == self.first else self.retry_results
        )
        inventory(reports, results)

    def recover(self) -> dict[str, Path]:
        return RECOVERY.run_profile_tests(
            self.command, self.reports, self.bundle, "SIM", "4600"
        )

    def test_selective_retry_uses_the_remaining_budget_and_both_bundles(
        self,
    ) -> None:
        bundles = self.recover()
        self.assertEqual(set(bundles), PROFILE_IDS)
        self.assertEqual(bundles[EN], self.first / self.bundle.name)
        self.assertEqual(bundles[BROKEN], self.bundle)
        self.assertEqual(bundles[RU], self.bundle)
        self.reboot.assert_called_once_with("SIM", self.first, "4600")
        first, retry = self.invoke.call_args_list
        self.assertEqual(first.kwargs["timeout"], 3600)
        self.assertAlmostEqual(retry.kwargs["timeout"], 974.356)
        self.assertEqual(
            retry.args[0],
            [
                "xcodebuild",
                *(
                    f"-only-testing:DYAppUITests/{name.removesuffix('()')}"
                    for name in sorted(PROFILE_IDS - {EN})
                ),
                "test",
            ],
        )
        self.assertEqual(
            (self.first / "tests.log").read_text(), self.first_log
        )
        self.assertTrue((self.reports / "tests.log").is_file())
        self.assertTrue((self.first / "tests.json").is_file())
        self.assertTrue((self.reports / "tests.json").is_file())
        receipt = json.loads(
            (self.reports / "profile-inventory.json").read_text()
        )
        self.assertEqual(receipt[EN], "launch-recovery/ios.xcresult")
        self.assertEqual(receipt[RU], "ios.xcresult")
        with patch.object(LOGS, "run") as export:
            LOGS.export_localized_attachments(
                self.reports / "attachments", bundles, "profile", (EN, RU)
            )
        for call, name in zip(export.call_args_list, (EN, RU), strict=True):
            arguments = call.args[0]
            self.assertEqual(
                arguments[arguments.index("--path") + 1], str(bundles[name])
            )
            self.assertEqual(arguments[arguments.index("--test-id") + 1], name)

    def test_all_unstarted_after_an_explicit_runner_bootstrap_failure(
        self,
    ) -> None:
        self.first_results.clear()
        self.first_log = RUNNER_EXIT
        self.retry_results = dict.fromkeys(PROFILE_IDS, "Passed")
        self.assertEqual(
            self.recover(), dict.fromkeys(PROFILE_IDS, self.bundle)
        )

    def test_real_assertion_in_first_attempt_never_retries(self) -> None:
        self.first_log += (
            "/source/ProfileUITests.swift:20: error: "
            "-[DYAppUITests.ProfileUITests "
            "testPublishedProfileEvidenceInEnglish] : XCTAssertTrue failed\n"
        )
        with self.assertRaisesRegex(RuntimeError, "initial xcodebuild failed"):
            self.recover()
        self.invoke.assert_called_once()
        self.reboot.assert_not_called()

    def test_unaccounted_started_case_never_retries(self) -> None:
        self.first_log += case_start(RU)
        with self.assertRaisesRegex(RuntimeError, "first-attempt"):
            self.recover()
        self.invoke.assert_called_once()
        self.reboot.assert_not_called()

    def test_first_skipped_case_never_retries(self) -> None:
        self.first_log += case_start(RU)
        self.first_results[RU] = "Skipped"
        with self.assertRaisesRegex(RuntimeError, "first-attempt"):
            self.recover()
        self.invoke.assert_called_once()
        self.reboot.assert_not_called()

    def test_retry_launch_failure_is_fatal(self) -> None:
        self.retry_log = self.first_log
        with self.assertRaisesRegex(RuntimeError, "launch failure"):
            self.recover()
        self.assertEqual(self.invoke.call_count, 2)

    def test_retry_skipped_case_is_fatal(self) -> None:
        self.retry_results[RU] = "Skipped"
        with self.assertRaisesRegex(ValueError, "passing results"):
            self.recover()
        self.assertEqual(self.invoke.call_count, 2)

    def test_retry_missing_case_is_fatal(self) -> None:
        self.retry_results.pop(RU)
        with self.assertRaisesRegex(ValueError, "missing="):
            self.recover()
        self.assertEqual(self.invoke.call_count, 2)

    def test_exhausted_deadline_never_starts_retry(self) -> None:
        self.clock.side_effect = [1000, 4600]
        with self.assertRaisesRegex(RuntimeError, "exhausted"):
            self.recover()
        self.invoke.assert_called_once()
