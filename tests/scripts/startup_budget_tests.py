"""The D6 gate requires ten launches and the approved environment identity."""

import importlib.util
import json
from pathlib import Path
import unittest

SCRIPT = (
    Path(__file__).resolve().parents[2]
    / "tools/scripts/check-startup-budget.py"
)
SPEC = importlib.util.spec_from_file_location("check_startup_budget", SCRIPT)
assert SPEC is not None and SPEC.loader is not None
budget = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(budget)
SOURCE = "1" * 40


def report(duration: int, runner: str = "fixture-runner") -> bytes:
    samples = [
        {
            "warmup": index == 0,
            "previous_process_terminated": True,
            "process_start_ns": 10,
            "rendered_ready_ns": 10 + (1_000_000 if index == 0 else duration),
        }
        for index in range(10)
    ]
    return json.dumps(
        {
            "platform": "android",
            "source_sha": SOURCE,
            "configuration": "Release",
            "build_sha256": "2" * 64,
            "fixture_sha256": "3" * 64,
            "runner": runner,
            "runtime": "fixture-runtime",
            "profile": "fixture-profile",
            "samples": samples,
        }
    ).encode()


class StartupBudget(unittest.TestCase):
    def test_exact_budget_excludes_warmup_and_rejects_one_nanosecond_more(
        self,
    ) -> None:
        baseline = budget.series(report(100), SOURCE)
        self.assertTrue(
            budget.compare(baseline, budget.series(report(110), SOURCE))[
                "passed"
            ]
        )
        self.assertFalse(
            budget.compare(baseline, budget.series(report(111), SOURCE))[
                "passed"
            ]
        )

    def test_refuses_a_mismatched_environment(self) -> None:
        with self.assertRaisesRegex(
            ValueError, "measurement identities differ"
        ):
            budget.compare(
                budget.series(report(100), SOURCE),
                budget.series(report(100, "other-runner"), SOURCE),
            )

    def test_rejects_missing_launch_and_incorrect_source(self) -> None:
        data = json.loads(report(100))
        data["samples"].pop()
        with self.assertRaisesRegex(ValueError, "nine measured starts"):
            budget.series(json.dumps(data).encode(), SOURCE)
        with self.assertRaisesRegex(ValueError, "Unexpected report source"):
            budget.series(report(100), "4" * 40)

    def test_rejects_missing_termination_evidence_and_swapped_events(
        self,
    ) -> None:
        data = json.loads(report(100))
        sample = data["samples"][1]
        sample["previous_process_terminated"] = False
        with self.assertRaisesRegex(ValueError, "Cold launch is unproven"):
            budget.series(json.dumps(data).encode(), SOURCE)
        sample["previous_process_terminated"] = True
        sample["rendered_ready_ns"] = sample["process_start_ns"]
        with self.assertRaisesRegex(ValueError, "Invalid event timestamps"):
            budget.series(json.dumps(data).encode(), SOURCE)
