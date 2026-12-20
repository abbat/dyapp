"""Regression tests for XCTest simulator launch and recovery."""

import io
from pathlib import Path
from queue import Queue
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import apple_node_readiness
import apple_test_logs as LOGS


ROOT = Path(__file__).resolve().parents[1]


class AppleNodeReadiness(unittest.TestCase):
    def test_only_the_child_tcp_announcement_marks_readiness(self) -> None:
        before = (
            b"opening bootstrap stores\n"
            b"listening address=/ip4/127.0.0.1/udp/33445/quic-v1\n"
            b"listening address=/ip4/127.0.0.1/tcp/33446\n"
        )
        address = "/ip4/127.0.0.1/tcp/33445"
        marker = f"\x1b[32m INFO\x1b[0m listening address={address}\n".encode()
        after = b"ready for requests\n"
        for stream, expected in (
            (before, False),
            (before + marker + after, True),
        ):
            with self.subTest(expected=expected):
                report = io.BytesIO()
                ready: Queue[bool] = Queue()
                apple_node_readiness.record_output(
                    io.BytesIO(stream),
                    report,
                    address,
                    ready,
                )
                self.assertIs(ready.get_nowait(), expected)
                self.assertTrue(ready.empty())
                self.assertEqual(report.getvalue(), stream)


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
