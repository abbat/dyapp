"""Regression coverage for retained iOS loopback transition diagnostics."""

import json
from pathlib import Path
import tempfile
import unittest

import apple_test_logs

ROOT = Path(__file__).resolve().parents[2]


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
