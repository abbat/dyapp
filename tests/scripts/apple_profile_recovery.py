"""Retry an iOS Profile launch failure within the original XCTest budget."""

from collections.abc import Sequence
import json
from pathlib import Path
import re
import subprocess
import time

from apple_profile_inventory import (
    PROFILE_IDS,
    profile_results,
    validate_profile_inventory,
)
from apple_test_logs import (
    only_launch_failures,
    read_failed_test_summary,
    reboot_simulator,
    record_test_inventory,
    retain_launch_attempt,
    run,
    run_apple_tests,
    xctest_timeout,
)


PROFILE_SELECTOR = "-only-testing:DYAppUITests/ProfileUITests"
CASE = r"\[DYAppUITests\.ProfileUITests (test\w+)\]"
STARTED = re.compile(rf"^Test Case '-{CASE}' started", re.MULTILINE)
LAUNCH_FAILED = re.compile(
    rf"^<unknown>:0: error: -{CASE} : "
    r"Failed to get background assertion for target app with pid \d+: "
    r"Timed out while acquiring background assertion\.$",
    re.MULTILINE,
)


def execute_tests(
    command: list[str],
    reports: Path,
    bundle: Path,
    simulator: str | None,
    deadline: str | None,
    platform: str,
) -> dict[str, Path]:
    if PROFILE_SELECTOR in command and simulator is not None:
        try:
            return run_profile_tests(
                command, reports, bundle, simulator, deadline
            )
        except (OSError, ValueError, subprocess.SubprocessError) as error:
            raise RuntimeError(
                f"iOS Profile inventory invalid: {error}"
            ) from error
    run_apple_tests(
        command,
        reports,
        bundle,
        simulator,
        deadline,
        recover=platform == "ios",
    )
    return {}


def profile_ids(pattern: re.Pattern[str], log: str) -> set[str]:
    return {f"ProfileUITests/{name}()" for name in pattern.findall(log)}


def first_profile_passes(reports: Path, bundle: Path) -> set[str]:
    log = (reports / "tests.log").read_text(errors="replace")
    launch_failed = profile_ids(LAUNCH_FAILED, log)
    started = profile_ids(STARTED, log)
    errors = log.count(": error: -[")
    bootstrap_failed = "Test Case " not in log and errors == 0
    if bootstrap_failed and not bundle.exists():
        # The runner can terminate before XCTest has a case or result bundle.
        return set()
    read_failed_test_summary(bundle, reports)
    record_test_inventory(reports, bundle)
    results = profile_results(json.loads((reports / "tests.json").read_text()))
    passed = {name for name, result in results.items() if result == "Passed"}
    failed = {name for name, result in results.items() if result == "Failed"}
    if (
        set(results) != passed | failed
        or set(results) - PROFILE_IDS
        or started != set(results)
        or failed != launch_failed
        or errors != len(launch_failed)
        or (not failed and not bootstrap_failed)
    ):
        raise RuntimeError("Unexpected first-attempt iOS Profile results")
    verify_profile_summary(reports, len(passed), len(failed))
    return passed


def run_profile_tests(
    command: Sequence[str],
    reports: Path,
    bundle: Path,
    simulator: str,
    deadline: str | None,
) -> dict[str, Path]:
    # The unhosted fallback also shares one budget across both invocations.
    if deadline is None:
        deadline = str(int(time.time()) + 3600)
    test_log = reports / "tests.log"
    try:
        run(command, test_log, timeout=xctest_timeout(deadline, time.time()))
    except RuntimeError:
        if not only_launch_failures(test_log):
            raise
    else:
        verify_profile_log(test_log)
        return {}
    first = retain_launch_attempt(reports, bundle, simulator)
    first_bundle = first / bundle.name
    passed = first_profile_passes(first, first_bundle)
    pending = PROFILE_IDS - passed
    selectors = [
        f"-only-testing:DYAppUITests/{name.removesuffix('()')}"
        for name in sorted(pending)
    ]
    retry = list(command)
    index = retry.index(PROFILE_SELECTOR)
    retry[index : index + 1] = selectors
    reboot_simulator(simulator, first, deadline)
    run(retry, test_log, timeout=xctest_timeout(deadline, time.time()))
    verify_profile_log(test_log)
    verify_profile_retry(reports, bundle, pending)
    bundles = {
        name: first_bundle if name in passed else bundle
        for name in PROFILE_IDS
    }
    receipt = {
        name: str(path.relative_to(reports)) for name, path in bundles.items()
    }
    (reports / "profile-inventory.json").write_text(
        json.dumps(receipt, sort_keys=True, indent=2) + "\n"
    )
    return bundles


def verify_profile_log(log: Path) -> None:
    if only_launch_failures(log):
        raise RuntimeError(
            "iOS Profile launch failure in a successful command"
        )
    if ": error: -[" in log.read_text(errors="replace"):
        raise RuntimeError("iOS Profile XCTest reported an assertion failure")


def verify_profile_retry(
    reports: Path, bundle: Path, pending: set[str]
) -> None:
    read_failed_test_summary(bundle, reports)
    record_test_inventory(reports, bundle)
    validate_profile_inventory(
        json.loads((reports / "tests.json").read_text()), pending
    )
    verify_profile_summary(reports, len(pending), 0)


def verify_profile_summary(reports: Path, passed: int, failed: int) -> None:
    summary = json.loads((reports / "summary.json").read_text())
    counts = {
        "totalTestCount": passed + failed,
        "passedTests": passed,
        "failedTests": failed,
        "skippedTests": 0,
    }
    if any(
        type(summary.get(key)) is not int or summary[key] != value
        for key, value in counts.items()
    ) or (passed and not failed and summary.get("result") != "Passed"):
        raise RuntimeError("Unexpected iOS Profile summary")
