"""Collect simulator logs for Apple CI failures."""

import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time
import typing


def retain_ios_diagnostic(
    export: typing.Callable[..., object], *args: object
) -> None:
    try:
        export(*args)
    except (
        OSError,
        RuntimeError,
        ValueError,
        subprocess.SubprocessError,
    ) as error:
        message = f"Partial iOS evidence export failed: {error}"
        print(message, file=sys.stderr)


def run(
    arguments: "typing.Sequence[str]",
    log: "Path",
    env: "typing.Mapping[str, str] | None" = None,
    timeout: "float | None" = None,
) -> None:
    try:
        with log.open("w") as output:
            result = subprocess.run(
                arguments,
                stdout=output,
                stderr=subprocess.STDOUT,
                check=False,
                env=env,
                timeout=timeout,
            )
    except subprocess.TimeoutExpired as error:
        raise RuntimeError(
            f"Command timed out after {timeout}s: {arguments}\n{log_tail(log)}"
        ) from error
    if result.returncode:
        # The check wrapper shows only this error, so it carries the log tail.
        raise RuntimeError(
            f"Command failed ({result.returncode}): {arguments}\n"
            f"{log_tail(log)}"
        )


def export_localized_attachments(
    attachments: Path,
    bundle: Path | dict[str, Path],
    scope: str,
    tests: tuple[str, str],
) -> None:
    errors = []
    for language, test in zip(("en", "ru"), tests, strict=True):
        stem = f"{scope}-{language}"
        source = bundle[test] if isinstance(bundle, dict) else bundle
        try:
            run(
                [
                    "xcrun",
                    "xcresulttool",
                    "export",
                    "attachments",
                    "--path",
                    str(source),
                    "--output-path",
                    str(attachments / stem),
                    "--test-id",
                    test,
                ],
                attachments.parent / f"attachments-{stem}.log",
            )
        except (OSError, RuntimeError) as error:
            errors.append(str(error))
    if errors:
        raise RuntimeError("\n".join(errors))


def has_failed_result(value: object) -> bool:
    if isinstance(value, dict):
        return value.get("result") == "Failed" or any(
            has_failed_result(item) for item in value.values()
        )
    if isinstance(value, list):
        return any(has_failed_result(item) for item in value)
    return False


def export_failure_attachments(reports: Path, bundle: Path) -> None:
    destination = reports / "attachments" / "failures"
    manifest_path = destination / "manifest.json"
    if manifest_path.exists() or not has_failed_result(
        json.loads((reports / "tests.json").read_text())
    ):
        return
    exported = reports / "failure-attachments"
    run(
        [
            "xcrun",
            "xcresulttool",
            "export",
            "attachments",
            "--path",
            str(bundle),
            "--output-path",
            str(exported),
        ],
        reports / "failure-attachments.log",
    )
    manifest = json.loads((exported / "manifest.json").read_text())
    destination.mkdir(parents=True, exist_ok=True)
    selected = []
    for test in manifest:
        items = []
        for item in test["attachments"]:
            suggested = item.get("suggestedHumanReadableName", "")
            if (
                not item.get("isAssociatedWithFailure", False)
                and "control failure" not in suggested
            ):
                continue
            name = Path(item["exportedFileName"])
            if name.name != str(name):
                raise ValueError("Unsafe exported attachment name")
            if name.suffix not in (".png", ".txt"):
                continue
            shutil.copy2(exported / name, destination / name)
            items.append(item)
        if items:
            selected.append(
                {
                    "testIdentifier": test.get("testIdentifier", ""),
                    "attachments": items,
                }
            )
    manifest_path.write_text(json.dumps(selected, indent=2))
    export_audit_findings(reports, exported, manifest)


def export_audit_findings(
    reports: Path, exported: Path, manifest: list[dict[str, typing.Any]]
) -> None:
    findings = []
    for test in manifest:
        for item in test["attachments"]:
            suggested = item.get("suggestedHumanReadableName", "")
            if not suggested.startswith(
                "accessibility-audit-"
            ) or not suggested.endswith(".txt"):
                continue
            name = Path(item["exportedFileName"])
            if name.name != str(name):
                raise ValueError("Unsafe exported attachment name")
            finding = (exported / name).read_text()
            findings.append(
                f"{test.get('testIdentifier', '')}: {suggested}\n{finding}"
            )
    if findings:
        report = "\n\n".join(findings)
        (reports / "audit-findings.txt").write_text(report + "\n")
        print(
            f"Native accessibility audit findings:\n{report}", file=sys.stderr
        )


def record_test_inventory(reports: Path, bundle: Path) -> None:
    command = [
        "xcrun",
        "xcresulttool",
        "get",
        "test-results",
        "tests",
        "--path",
        str(bundle),
    ]
    try:
        tests = subprocess.check_output(command, text=True, timeout=30)
    except subprocess.TimeoutExpired:
        print(
            "XCTest inventory export timed out after 30s; retrying",
            file=sys.stderr,
        )
        tests = subprocess.check_output(command, text=True, timeout=90)
    (reports / "tests.json").write_text(tests)
    try:
        export_failure_attachments(reports, bundle)
    except (
        OSError,
        ValueError,
        RuntimeError,
        subprocess.SubprocessError,
    ) as error:
        print(
            f"Failure attachment export unavailable: {error}", file=sys.stderr
        )


def failed_test_summary(bundle: Path, reports: Path) -> list[str]:
    if not bundle.is_dir():
        return []
    try:
        failures = read_failed_test_summary(bundle, reports)
    except subprocess.TimeoutExpired:
        failures = ["XCTest failure summary timed out"]
    try:
        record_test_inventory(reports, bundle)
    except (OSError, subprocess.SubprocessError) as error:
        failures.append(f"XCTest inventory unavailable: {error}")
    return failures


def read_failed_test_summary(bundle: Path, reports: Path) -> list[str]:
    result = subprocess.run(
        [
            "xcrun",
            "xcresulttool",
            "get",
            "test-results",
            "summary",
            "--path",
            str(bundle),
        ],
        capture_output=True,
        text=True,
        check=False,
        timeout=30,
    )
    if result.returncode:
        return []
    (reports / "summary.json").write_text(result.stdout)
    try:
        issues = json.loads(result.stdout).get("testFailures", [])
    except json.JSONDecodeError:
        return []
    return [
        f"XCTest failure: {issue.get('testName')}: "
        f"{str(issue.get('failureText'))[:600]}"
        for issue in issues[:10]
    ]


def log_tail(log: Path) -> str:
    diagnostics = []
    with log.open(errors="replace") as output:
        for line in output:
            if re.search(
                r": error:|fatal error:|Undefined symbols|"
                r"linker command failed",
                line,
            ):
                diagnostics.append(line.rstrip())
    with log.open("rb") as output:
        output.seek(max(0, log.stat().st_size - 4096))
        tail = output.read().decode(errors="replace")
    details = "\n".join(diagnostics[-40:])
    return f"{details}\n{tail}" if details else tail


def only_launch_failures(test_log: Path) -> bool:
    try:
        lines = test_log.read_text(errors="replace").splitlines()
    except FileNotFoundError:
        return False
    failures = [line for line in lines if ": error: -[" in line]
    if failures:
        return all(
            "Failed to get background assertion for target app" in line
            and "Timed out while acquiring background assertion" in line
            for line in failures
        )
    return not any(line.startswith("Test Case ") for line in lines) and any(
        "DYAppUITests-Runner" in line
        and "Early unexpected exit, operation never finished bootstrapping"
        in line
        and "signal kill before starting test execution" in line
        for line in lines
    )


def xctest_timeout(deadline: str | None, now: float) -> float:
    limit = 60 * 60
    remaining = limit if deadline is None else min(limit, int(deadline) - now)
    if remaining <= 0:
        raise RuntimeError("iOS CI preparation exhausted the XCTest budget")
    return remaining


def reboot_simulator(
    simulator: str, reports: Path, deadline: str | None = None
) -> None:
    run(
        ["xcrun", "simctl", "shutdown", simulator],
        reports / "shutdown.log",
        timeout=min(30, xctest_timeout(deadline, time.time())),
    )
    run(
        ["xcrun", "simctl", "bootstatus", simulator, "-b"],
        reports / "boot.log",
        timeout=min(180, xctest_timeout(deadline, time.time())),
    )


_LOOPBACK_TRANSITION = re.compile(
    r"^\s*t =\s+[0-9.]+s\s+UI_SMOKE_TRANSITION:"
    r"(loopback-editor|loopback-answer|loopback-keyboard|loopback-continue):"
    r"(start|done|error)\s*$"
)


def record_loopback_transition(log: Path, report: Path) -> None:
    if not log.is_file():
        return
    latest = failed = None
    with log.open(errors="replace") as events:
        for line in events:
            if line.startswith("Test Case "):
                outcome = line.rsplit("' ", 1)[-1]
                if outcome.startswith("started"):
                    latest = None
                if outcome.startswith(("failed", "exceeded execution time")):
                    failed = latest
            if match := _LOOPBACK_TRANSITION.fullmatch(line):
                latest = {"operation": match[1], "phase": match[2]}
    result = {"last_transition": latest, "last_failed_transition": failed}
    report.write_text(json.dumps(result) + "\n")


def run_apple_tests(
    command: typing.Sequence[str],
    reports: Path,
    result_bundle: Path,
    simulator: str | None,
    deadline: str | None,
    recover: bool,
) -> None:
    test_log = reports / "tests.log"
    launch_error = None
    try:
        run(command, test_log, timeout=xctest_timeout(deadline, time.time()))
    except RuntimeError as error:
        launch_error = error
    if not recover or simulator is None or not only_launch_failures(test_log):
        if launch_error is not None:
            raise launch_error
        return

    first = retain_launch_attempt(reports, result_bundle, simulator)
    reboot_simulator(simulator, first)
    run(command, test_log, timeout=xctest_timeout(deadline, time.time()))


def retain_launch_attempt(reports: Path, bundle: Path, simulator: str) -> Path:
    keep_launch_failure_log(reports, simulator)
    first = reports / "launch-recovery"
    first.mkdir()
    for path in (
        reports / "tests.log",
        bundle,
        reports / "launch-assertion.log",
    ):
        if path.exists():
            shutil.move(str(path), str(first / path.name))
    return first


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


def keep_termination_failure_log(reports: Path, simulator: str | None) -> None:
    if simulator is None:
        return
    test_log = reports / "tests.log"
    if not test_log.is_file():
        return
    with test_log.open(errors="replace") as source:
        failed = any(
            ": error: -[" in line
            and "Failed to terminate com.dyapp.ios:" in line
            for line in source
        )
    if failed:
        keep_log(
            reports,
            simulator,
            "termination-failure.log",
            '(process == "runningboardd" OR process == "SpringBoard" OR '
            'process == "testmanagerd" OR process == "launchd") AND '
            'eventMessage CONTAINS[c] "com.dyapp.ios"',
            window="70m",
        )
