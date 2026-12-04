"""Collect simulator logs for Apple CI failures."""

from pathlib import Path
import subprocess


def only_launch_assertion_failures(test_log: Path) -> bool:
    try:
        lines = test_log.read_text(errors="replace").splitlines()
    except FileNotFoundError:
        return False
    failures = [line for line in lines if ": error: -[" in line]
    return bool(failures) and all(
        "Failed to get background assertion for target app" in line
        and "Timed out while acquiring background assertion" in line
        for line in failures
    )


def keep_log(
    reports: Path,
    simulator: str | None,
    name: str,
    predicate: str,
    *,
    window: str = "3h",
) -> None:
    """Save the unified log lines matching predicate as name."""
    spawn = ["xcrun", "simctl", "spawn", simulator] if simulator else []
    with (reports / name).open("w") as output:
        try:
            subprocess.run(
                spawn
                + [
                    "log",
                    "show",
                    "--last",
                    window,
                    "--style",
                    "compact",
                    "--predicate",
                    predicate,
                ],
                stdout=output,
                stderr=subprocess.STDOUT,
                check=False,
                timeout=60,
            )
        except subprocess.TimeoutExpired:
            output.write("log show timed out\n")


def keep_launch_failure_log(reports: Path, simulator: str | None) -> None:
    if simulator is None:
        return
    test_log = reports / "tests.log"
    if not test_log.is_file():
        return
    with test_log.open(errors="replace") as source:
        assertion_timeout = any(
            "Timed out while acquiring background assertion" in line
            for line in source
        )
    if assertion_timeout:
        keep_log(
            reports,
            simulator,
            "launch-assertion.log",
            '(process == "runningboardd" OR process == "SpringBoard" OR '
            'process == "testmanagerd") AND '
            'eventMessage CONTAINS[c] "com.dyapp.ios"',
            window="70m",
        )
