"""Drive the native app-lock test on a prepared disposable Android emulator."""

import argparse
from pathlib import Path
import subprocess
import sys

from android_instrumentation import ProgressEvent, run, write_event

ADB = ["adb", "-s", "emulator-5554"]
TEST_CLASS = "com.dyapp.SystemAppLockTests"
TEST_METHOD = "nativePromptKeepsContentLockedUntilAndroidAuthenticates"
TEST_RUNNER = "com.dyapp.test/androidx.test.runner.AndroidJUnitRunner"
ENROLL_CLASS = "com.dyapp.GuestFingerprintEnrollmentTests"
ENROLL_METHOD = "enrollEmulatedFingerprintThroughSettings"


def emulator_fingerprint(finger: int) -> None:
    try:
        subprocess.run(
            [*ADB, "emu", "finger", "touch", str(finger)],
            check=True,
            timeout=15,
        )
    finally:
        subprocess.run(
            [*ADB, "emu", "finger", "remove"], check=True, timeout=15
        )


def instrument(
    pin: str,
    report: Path,
    test_class: str,
    method: str,
    fingers: tuple[int, ...],
) -> int:
    command = [
        *ADB,
        "shell",
        "am",
        "instrument",
        "-w",
        "-r",
        "-e",
        "systemAppLockPin",
        pin,
        "-e",
        "class",
        f"{test_class}#{method}",
        TEST_RUNNER,
    ]
    completed = 0
    with (
        report.open("wb") as output,
        report.with_suffix(".progress.jsonl").open(
            "w", encoding="utf-8"
        ) as timing,
    ):

        def record(event: ProgressEvent) -> None:
            nonlocal completed
            write_event(timing, event)
            if event["event"] != "phase_completed":
                return
            if (event["test_class"], event["test"]) != (test_class, method):
                raise ValueError("Unexpected system app-lock phase owner")
            if completed >= len(fingers):
                raise ValueError("Unexpected extra system app-lock phase")
            emulator_fingerprint(fingers[completed])
            completed += 1

        rc = run(
            command, output, timeout=150, emit=record, phase_callbacks=True
        )
    if rc:
        return rc
    verify(report)
    if completed < (len(fingers) if test_class == TEST_CLASS else 2):
        raise ValueError("Missing fingerprint phases")
    return 0


def verify(report: Path) -> None:
    subprocess.run(
        [
            "python3",
            "-B",
            str(Path(__file__).with_name("check-instrumentation-results.py")),
            str(report),
            "1",
        ],
        check=True,
        timeout=30,
    )


def retain_enrollment_screen(report: Path) -> None:
    try:
        screenshot = subprocess.run(
            [*ADB, "exec-out", "screencap", "-p"],
            check=True,
            capture_output=True,
            timeout=15,
        ).stdout
        if screenshot.startswith(b"\x89PNG\r\n\x1a\n"):
            report.with_suffix(".failure.png").write_bytes(screenshot)
    except (OSError, subprocess.SubprocessError) as error:
        print(f"Fingerprint enrollment screenshot: {error}", file=sys.stderr)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--report", type=Path, required=True)
    parser.add_argument("--fixture-pin", required=True)
    args = parser.parse_args()
    pin = args.fixture_pin
    if (
        len(pin) != 6
        or not pin.isascii()
        or not pin.isdecimal()
        or pin == pin[::-1]
    ):
        parser.error("Use a non-palindromic six-digit guest-only PIN")

    def device(*command: str) -> None:
        subprocess.run([*ADB, "shell", *command], check=True, timeout=30)

    device("locksettings", "set-pin", pin)
    try:
        enrollment = args.report.with_name("fingerprint-enrollment.txt")
        enrolled = False
        try:
            result = instrument(
                pin, enrollment, ENROLL_CLASS, ENROLL_METHOD, (1,) * 13
            )
            enrolled = result == 0
        finally:
            if not enrolled:
                retain_enrollment_screen(enrollment)
        if not enrolled:
            return 1
        if instrument(pin, args.report, TEST_CLASS, TEST_METHOD, (2, 1)):
            return 1
    finally:
        try:
            device("am", "force-stop", "com.android.settings")
            device("am", "force-stop", "com.dyapp")
        finally:
            device("locksettings", "clear", "--old", pin)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
