"""Force-stop the lifecycle emulator app after its publication proof advances."""

import argparse
import subprocess
from pathlib import Path

from android_instrumentation import ProgressEvent, run, write_event

ADB = ["adb", "-s", "emulator-5554"]
TEST_CLASS = "com.dyapp.ProfilePublicationRestartTests"
TEST_METHOD = "savedPublicationSurvivesProcessRestart"


def interrupt(report: Path) -> None:
    interrupted = False
    command = [
        *ADB,
        "shell",
        "am",
        "instrument",
        "-w",
        "-r",
        "-e",
        "publicationRestartPhase",
        "interrupt",
        "-e",
        "class",
        TEST_CLASS,
        "com.dyapp.test/androidx.test.runner.AndroidJUnitRunner",
    ]
    with (
        report.open("wb") as output,
        report.with_suffix(".progress.jsonl").open(
            "w", encoding="utf-8"
        ) as timing,
    ):

        def record(event: ProgressEvent) -> None:
            nonlocal interrupted
            write_event(timing, event)
            if (
                event["event"] == "phase_completed"
                and event["test_class"] == TEST_CLASS
                and event["test"] == TEST_METHOD
                and not interrupted
            ):
                subprocess.run(
                    [*ADB, "shell", "am", "force-stop", "com.dyapp"],
                    check=True,
                    timeout=30,
                )
                interrupted = True

        try:
            run(
                command, output, timeout=300, emit=record, phase_callbacks=True
            )
        except RuntimeError as error:
            if (
                not interrupted
                or str(error)
                != "Android instrumentation ended without a final result"
            ):
                raise
    if not interrupted:
        raise RuntimeError(
            f"Publication proof never signalled readiness: {report}"
        )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    interrupt(parser.parse_args().report)


if __name__ == "__main__":
    main()
