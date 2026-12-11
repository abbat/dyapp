"""Regression tests for recovering from XCTest simulator launch failures."""

from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import apple_test_logs as LOGS


ROOT = Path(__file__).resolve().parents[1]


class AppleLaunchRecovery(unittest.TestCase):
    def test_launch_assertion_recovery_after_xctest_retry_passes(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with TemporaryDirectory(dir=build) as temporary:
            reports = Path(temporary)
            log = reports / "tests.log"
            log.write_text(
                "<unknown>:0: error: -[Test test] : "
                "Failed to get background assertion for target app "
                "with pid 1: "
                "Timed out while acquiring background assertion.\n"
                "Test Case '-[Test test]' passed (1 second).\n"
            )
            with (
                patch.object(LOGS, "keep_launch_failure_log"),
                patch.object(LOGS, "reboot_simulator") as reboot,
                patch.object(LOGS, "run") as invoke,
            ):
                LOGS.run_apple_tests(
                    ["xcodebuild", "test"],
                    reports,
                    reports / "ios.xcresult",
                    "SIM",
                    None,
                    True,
                )
            reboot.assert_called_once_with("SIM", reports / "launch-recovery")
            self.assertEqual(invoke.call_count, 2)
            self.assertTrue(
                (reports / "launch-recovery" / "tests.log").is_file()
            )
