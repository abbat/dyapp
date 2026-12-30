"""The D6 gate requires ten launches and the approved environment identity."""

import hashlib
import importlib.util
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

SCRIPT = (
    Path(__file__).resolve().parents[2]
    / "tools/scripts/check-startup-budget.py"
)
SPEC = importlib.util.spec_from_file_location("check_startup_budget", SCRIPT)
assert SPEC is not None and SPEC.loader is not None
budget = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(budget)
ANDROID_SCRIPT = (
    Path(__file__).resolve().parents[2]
    / "tools/scripts/record-android-startup.py"
)
ANDROID_SPEC = importlib.util.spec_from_file_location(
    "record_android_startup", ANDROID_SCRIPT
)
assert ANDROID_SPEC is not None and ANDROID_SPEC.loader is not None
android = importlib.util.module_from_spec(ANDROID_SPEC)
ANDROID_SPEC.loader.exec_module(android)
MAC_SCRIPT = (
    Path(__file__).resolve().parents[2] / "tools/scripts/macos-startup.py"
)
MAC_SPEC = importlib.util.spec_from_file_location("macos_startup", MAC_SCRIPT)
assert MAC_SPEC is not None and MAC_SPEC.loader is not None
macos = importlib.util.module_from_spec(MAC_SPEC)
MAC_SPEC.loader.exec_module(macos)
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

    def test_android_report_binds_signed_apk_and_runtime(self) -> None:
        build = Path(__file__).resolve().parents[2] / "build"
        build.mkdir(exist_ok=True)
        with TemporaryDirectory(dir=build) as temporary:
            root = Path(temporary)
            apk = root / "app-startup.apk"
            apk.write_bytes(b"signed-release-apk")
            samples = root / "samples.json"
            samples.write_text(json.dumps(json.loads(report(100))["samples"]))
            output = root / "cold-start-android.json"
            android.write_report(
                apk,
                samples,
                output,
                SOURCE,
                "runner",
                "runtime",
            )
            measured = budget.series(output.read_bytes(), SOURCE)
            self.assertEqual(measured.median, 100)
            self.assertEqual(
                measured.build,
                hashlib.sha256(b"signed-release-apk").hexdigest(),
            )
            self.assertEqual(measured.identity[0], "android")

    def test_macos_layout_and_report(self) -> None:
        self.assertEqual(macos.ctypes.sizeof(macos.BsdInfo), 136)
        build = Path(__file__).resolve().parents[2] / "build"
        build.mkdir(exist_ok=True)
        with TemporaryDirectory(dir=build) as temporary:
            root = Path(temporary)
            executable = root / "dyapp-macos"
            executable.write_bytes(b"release-macos-app")
            output = root / "cold-start-macos.json"
            macos.write_report(
                executable,
                json.loads(report(100))["samples"],
                output,
                SOURCE,
                "runner",
                "runtime",
            )
            measured = budget.series(output.read_bytes(), SOURCE)
            self.assertEqual(measured.median, 100)
            self.assertEqual(
                measured.build,
                hashlib.sha256(b"release-macos-app").hexdigest(),
            )
            self.assertEqual(measured.identity[0], "macos")
