"""Observe Android 12 periodic mail in and out of idle."""

import argparse
from collections.abc import Callable, Iterator
from contextlib import contextmanager, ExitStack
from dataclasses import dataclass
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
import re
import subprocess
import threading
import time

ADB = ("adb", "-s", "emulator-5554")
APP = "com.dyapp"
SERVICE = f"{APP}/.MailJob"
PROBE_URL = "http://10.0.2.2:33449/dyapp-validated"
JOB_HEADER = re.compile(rf"^JOB #\S+/1:.* {re.escape(SERVICE)}\s*$")
OTHER_JOB = re.compile(r"^JOB #\S+:")
JOB_EVENT = re.compile(
    rf"\b(START-P|STOP(?:-P)?): #\S+/1 {re.escape(SERVICE)}(?:\s|$)"
)
RUN_WINDOW = re.compile(r"^Run time: earliest=\S+, latest=([^, ]+)")
DURATION = re.compile(
    r"([+-])(?:(\d+)d)?(?:(\d+)h)?(?:(\d+)m)?(?:(\d+)s)?(?:(\d+)ms)?$"
)
PROBE_KEYS = (
    "test_url_expiration_time",
    "test_captive_portal_http_url",
    "captive_portal_use_https",
)


@dataclass(frozen=True)
class Job:
    latest: float
    constraints: frozenset[str]
    events: tuple[str, ...]


def duration(value: str) -> float:
    match = DURATION.fullmatch(value)
    if value == "0":
        return 0
    if not match or not any(match.groups()[1:]):
        raise ValueError(f"Unknown JobScheduler duration: {value}")
    total = sum(
        int(unit or 0) * multiplier
        for unit, multiplier in zip(
            match.groups()[1:], (86400, 3600, 60, 1, 0.001), strict=True
        )
    )
    return total if match[1] == "+" else -total


def read_job(dump: str) -> Job:
    lines = iter(line.strip() for line in dump.splitlines())
    if not any(JOB_HEADER.fullmatch(line) for line in lines):
        raise ValueError("Registered production MailJob 1 is missing")
    fields = []
    for line in lines:
        if OTHER_JOB.match(line) or line.startswith("Ready:"):
            break
        fields.append(line)
    interval = "PERIODIC: interval=+15m0s0ms "
    periodic = [line for line in fields if line.startswith(interval)]
    windows = [m[1] for line in fields if (m := RUN_WINDOW.match(line))]
    prefix = "Satisfied constraints:"
    satisfied = [line for line in fields if line.startswith(prefix)]
    if not (len(periodic) == len(windows) == len(satisfied) == 1):
        raise ValueError("Missing or unexpected periodic job evidence")
    if "PERSISTED" not in fields:
        raise ValueError("Missing or unexpected periodic job evidence")
    constraints = frozenset(satisfied[0][len(prefix) :].split()) & {
        "TIMING_DELAY",
        "CONNECTIVITY",
        "DEVICE_NOT_DOZING",
        "WITHIN_QUOTA",
        "BACKGROUND_NOT_RESTRICTED",
    }
    events = tuple(match[1] for match in JOB_EVENT.finditer(dump))
    return Job(duration(windows[0]), constraints, events)


class Probe(BaseHTTPRequestHandler):
    def do_GET(self) -> None:
        self.send_response(204 if self.path == "/dyapp-validated" else 404)
        self.end_headers()


def shell(*args: str) -> str:
    return subprocess.run(
        (*ADB, "shell", *args),
        check=True,
        capture_output=True,
        text=True,
        timeout=15,
    ).stdout.strip()


def snapshot(report: Path, label: str) -> Job:
    dump = shell("dumpsys", "-t", "8", "jobscheduler", APP)
    (report / f"{label}-jobscheduler.txt").write_text(dump + "\n")
    return read_job(dump)


@contextmanager
def validated_network() -> Iterator[None]:
    originals = {
        key: shell("device_config", "get", "connectivity", key)
        for key in PROBE_KEYS
    }
    values = (str(int(time.time() * 1000) + 35 * 60_000), PROBE_URL, "0")
    try:
        for key, value in zip(PROBE_KEYS, values, strict=True):
            shell("device_config", "put", "connectivity", key, value)
            if shell("device_config", "get", "connectivity", key) != value:
                raise RuntimeError(f"NetworkMonitor did not accept {key}")
        shell("svc", "wifi", "disable")
        shell("svc", "wifi", "enable")
        yield
    finally:
        for key, value in originals.items():
            verb = "delete" if value == "null" else "put"
            args = () if value == "null" else (value,)
            shell("device_config", verb, "connectivity", key, *args)
            if shell("device_config", "get", "connectivity", key) != value:
                raise RuntimeError(f"NetworkMonitor did not restore {key}")
        shell("svc", "wifi", "disable")
        shell("svc", "wifi", "enable")


def await_job(
    report: Path, label: str, accept: Callable[[Job], bool], timeout: float
) -> Job:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        job = snapshot(report, label)
        if accept(job):
            return job
    raise RuntimeError(f"Timed out observing the production job: {label}")


def inactive() -> bool:
    state = shell("am", "get-inactive", APP)
    if state not in {"Idle=false", "Idle=true"}:
        raise ValueError(f"Unexpected App Standby response: {state}")
    return state == "Idle=true"


def enforce_background(report: Path, label: str) -> None:
    activities = shell("dumpsys", "-t", "8", "activity", "activities")
    (report / f"{label}-activities.txt").write_text(activities + "\n")
    resumed = [
        line for line in activities.splitlines() if "ResumedActivity:" in line
    ]
    if any(APP + "/" in line for line in resumed):
        raise RuntimeError("The target application was in the foreground")


def hold(policy: str, report: Path, stack: ExitStack) -> None:
    stack.callback(shell, "dumpsys", "battery", "reset")
    shell("dumpsys", "battery", "unplug")
    if policy == "doze":
        stack.callback(shell, "dumpsys", "deviceidle", "unforce")
        shell("dumpsys", "deviceidle", "force-idle")
    else:
        if inactive():
            raise RuntimeError("Expected a fresh active standby fixture")
        stack.callback(shell, "am", "set-inactive", APP, "false")
        shell("am", "set-inactive", APP, "true")
    await_policy(policy, held=True)
    (report / "held-policy.txt").write_text(policy + "\n")


def is_held(policy: str) -> bool:
    if policy == "doze":
        return shell("dumpsys", "deviceidle", "get", "deep") == "IDLE"
    return inactive()


def await_policy(policy: str, *, held: bool) -> None:
    deadline = time.monotonic() + 30
    while time.monotonic() < deadline:
        if is_held(policy) == held:
            return
    raise RuntimeError(f"Android did not transition {policy} to held={held}")


def verify_policy(policy: str, report: Path) -> None:
    with validated_network():
        baseline = await_job(
            report,
            "before-idle",
            lambda job: "CONNECTIVITY" in job.constraints,
            120,
        )
        if baseline.events or not 0 < baseline.latest <= 900:
            raise RuntimeError("Expected the first periodic run to be pending")
        enforce_background(report, "before-idle")
        with ExitStack() as stack:
            hold(policy, report, stack)
            pending = snapshot(report, "idle-entered")
            if pending.events or pending.latest < 0 or not is_held(policy):
                raise RuntimeError("Idle policy was inactive at entry")
            # The scheduler reports how long its current window remains open.
            threading.Event().wait(pending.latest)
            later = await_job(
                report,
                "idle-due",
                lambda job: job.latest <= 0 or bool(job.events),
                30,
            )
            if later.events or not is_held(policy):
                raise RuntimeError("Periodic job ran while idle")
            enforce_background(report, "idle-due")
        await_policy(policy, held=False)
        stop_events = {"STOP", "STOP-P"}
        delivered = await_job(
            report,
            "after-idle",
            lambda job: bool(stop_events.intersection(job.events)),
            180,
        )
        first, *rest = delivered.events
        if first != "START-P" or len(rest) != 1 or rest[0] not in stop_events:
            raise RuntimeError(f"Unexpected job history: {delivered.events}")
        enforce_background(report, "after-idle")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("policy", choices=("probe", "doze", "standby"))
    parser.add_argument("report", type=Path, nargs="?")
    args = parser.parse_args()
    if args.policy == "probe":
        with HTTPServer(("127.0.0.1", 33449), Probe) as server:
            server.serve_forever()
    elif args.report is not None:
        verify_policy(args.policy, args.report)
    else:
        parser.error("A report directory is required")


if __name__ == "__main__":
    main()
