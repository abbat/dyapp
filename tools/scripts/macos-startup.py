"""Measure cold macOS starts from process birth to native readiness."""

from __future__ import annotations

import argparse
import ctypes
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import platform
import selectors
import socket
import subprocess
import sys
import tempfile
import time

DESKTOP_SPEC = importlib.util.spec_from_file_location(
    "desktop_smoke",
    Path(__file__).resolve().parents[2] / "tests/scripts/desktop-smoke.py",
)
assert DESKTOP_SPEC is not None and DESKTOP_SPEC.loader is not None
desktop = importlib.util.module_from_spec(DESKTOP_SPEC)
DESKTOP_SPEC.loader.exec_module(desktop)
DesktopSmoke = desktop.DesktopSmoke
start_smoke_node = desktop.start_smoke_node

SPEC = importlib.util.spec_from_file_location(
    "check_startup_budget", Path(__file__).with_name("check-startup-budget.py")
)
assert SPEC is not None and SPEC.loader is not None
budget = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(budget)
FIXTURE = "macos-existing-local-id-loopback-v1"
PROC_PIDTBSDINFO = 3


class BsdInfo(ctypes.Structure):
    _fields_ = [
        ("pbi_flags", ctypes.c_uint32),
        ("pbi_status", ctypes.c_uint32),
        ("pbi_xstatus", ctypes.c_uint32),
        ("pbi_pid", ctypes.c_uint32),
        ("pbi_ppid", ctypes.c_uint32),
        ("pbi_uid", ctypes.c_uint32),
        ("pbi_gid", ctypes.c_uint32),
        ("pbi_ruid", ctypes.c_uint32),
        ("pbi_rgid", ctypes.c_uint32),
        ("pbi_svuid", ctypes.c_uint32),
        ("pbi_svgid", ctypes.c_uint32),
        ("rfu_1", ctypes.c_uint32),
        ("pbi_comm", ctypes.c_char * 16),
        ("pbi_name", ctypes.c_char * 32),
        ("pbi_nfiles", ctypes.c_uint32),
        ("pbi_pgid", ctypes.c_uint32),
        ("pbi_pjobc", ctypes.c_uint32),
        ("e_tdev", ctypes.c_uint32),
        ("e_tpgid", ctypes.c_uint32),
        ("pbi_nice", ctypes.c_int32),
        ("pbi_start_tvsec", ctypes.c_uint64),
        ("pbi_start_tvusec", ctypes.c_uint64),
    ]


def process_start_ns(pid: int) -> int:
    info = BsdInfo()
    library = ctypes.CDLL("libSystem.B.dylib")
    size = library.proc_pidinfo(
        pid,
        PROC_PIDTBSDINFO,
        0,
        ctypes.byref(info),
        ctypes.sizeof(info),
    )
    if size != ctypes.sizeof(info):
        raise RuntimeError(f"proc_pidinfo failed for {pid}: {size}")
    return (
        int(info.pbi_start_tvsec) * 1_000_000_000
        + int(info.pbi_start_tvusec) * 1_000
    )


def read_observation(
    process: subprocess.Popen[bytes],
    selector: selectors.BaseSelector,
    deadline: float,
) -> tuple[str, int]:
    assert process.stdout is not None
    remaining = deadline - time.monotonic()
    if remaining <= 0 or not selector.select(remaining):
        raise RuntimeError("macOS readiness deadline expired")
    line = process.stdout.readline()
    if not line:
        if process.poll() is not None:
            raise RuntimeError("macOS app exited before readiness")
        return "", 0
    return line.decode(errors="replace").strip(), time.time_ns()


def observe(process: subprocess.Popen[bytes]) -> dict[str, int]:
    assert process.stdout is not None
    events: dict[str, int] = {}
    lines: list[str] = []
    deadline = time.monotonic() + 60
    selector = selectors.DefaultSelector()
    selector.register(process.stdout, selectors.EVENT_READ)
    try:
        while "ready" not in events:
            text, observed = read_observation(process, selector, deadline)
            if not text:
                continue
            lines.append(text)
            if text == "DYAPP_PAGE_LOAD_FINISHED":
                events["first_frame_observed_ns"] = observed
            elif text.startswith("UI_SMOKE_PASS:"):
                events["process_start_ns"] = process_start_ns(process.pid)
                events["ready"] = observed
    except Exception as error:
        raise RuntimeError("\n".join(lines[-30:])) from error
    finally:
        selector.close()
    return events


def launch(
    executable: Path,
    profile: Path,
    environment: dict[str, str],
) -> dict[str, int | bool]:
    running = subprocess.run(
        ["pgrep", "-x", "dyapp-macos"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        check=False,
    )
    if running.returncode == 0:
        raise RuntimeError("Previous macOS app process is still running")
    if running.returncode != 1:
        raise RuntimeError("Could not verify macOS process termination")
    process = subprocess.Popen(
        [
            str(executable),
            "--ui-test",
            "--ui-test-file",
            "--ui-test-step=launch:connected",
        ],
        env=dict(
            environment,
            DYAPP_TEST_CONFIG_DIR=str(profile),
            DYAPP_STARTUP_MEASUREMENT="1",
        ),
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        bufsize=0,
    )
    try:
        events = observe(process)
        if process.wait(timeout=30) != 0:
            raise RuntimeError("macOS readiness returned a failure")
        if "first_frame_observed_ns" not in events:
            raise RuntimeError("Page Load Finished was not observed")
    finally:
        if process.poll() is None:
            process.terminate()
            process.wait(timeout=10)
    return {
        "previous_process_terminated": True,
        "process_start_ns": events["process_start_ns"],
        "first_frame_observed_ns": events["first_frame_observed_ns"],
        "rendered_ready_ns": events["ready"],
    }


def write_report(
    executable: Path,
    samples: list[dict[str, int | bool]],
    output: Path,
    source: str,
    runner: str,
    runtime: str,
) -> None:
    with executable.open("rb") as stream:
        build = hashlib.file_digest(stream, "sha256").hexdigest()
    report = {
        "platform": "macos",
        "source_sha": source,
        "configuration": "Release",
        "build_sha256": build,
        "fixture_sha256": hashlib.sha256(FIXTURE.encode()).hexdigest(),
        "runner": runner,
        "runtime": runtime,
        "profile": "macos-release-existing-local-id-loopback",
        "samples": [
            {"warmup": index == 0, **sample}
            for index, sample in enumerate(samples)
        ],
    }
    data = json.dumps(report, sort_keys=True).encode()
    budget.series(data, source)
    output.write_bytes(data)


def prepare(
    executable: Path,
    dyappd: Path,
    profile: Path,
    output: Path,
) -> None:
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        seed = "127.0.0.1:%d" % probe.getsockname()[1]
    env = dict(
        os.environ,
        DYAPPD_LISTEN=f'["{seed}"]',
        DYAPPD_EXTERNAL=f'["{seed}"]',
        DYAPPD_STORAGE_DIR=str(profile / "fixture-node"),
        DYAPPD_ROLES='["store", "search", "media"]',
        DYAPPD_NETWORK_ID_POW_BITS="8",
        DYAPPD_SEARCH_MIN_PROFILE_POW_BITS="4",
        DYAPPD_LIMITS_SENDER_PUTS_PER_SECOND="256",
        DYAPPD_LIMITS_REQUESTS_PER_SECOND="2048",
    )
    subprocess.run(
        [dyappd, "keygen"],
        env=env,
        check=True,
        stdout=subprocess.DEVNULL,
        timeout=600,
    )
    log = profile / "node.log"
    log.write_text("")
    server = start_smoke_node(dyappd, env, seed, log)
    try:
        smoke = DesktopSmoke(str(executable))
        smoke.connect_identity(profile, ["--ui-test-file"], seed, profile)
        env.pop("DYAPP_AXE", None)
        samples = []
        for _ in range(10):
            samples.append(launch(executable, profile, env))
        source = subprocess.check_output(
            ["git", "rev-parse", "HEAD"], text=True
        ).strip()
        if source != os.environ["GITHUB_SHA"]:
            raise RuntimeError(
                "Measured macOS checkout differs from CI source"
            )
        runtime = ";".join(
            (platform.system(), platform.release(), platform.machine())
        )
        write_report(
            executable,
            samples,
            output,
            source,
            os.environ["RUNNER_NAME"],
            runtime,
        )
        print(output)
    finally:
        server.terminate()
        server.wait(timeout=30)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--executable", type=Path, required=True)
    parser.add_argument("--dyappd", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if sys.platform != "darwin":
        parser.exit(2, "macOS collector requires a macOS runner\n")
    if ctypes.sizeof(BsdInfo) != 136:
        parser.exit(1, "Unexpected proc_bsdinfo layout\n")
    args.output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=args.output.parent) as temporary:
        prepare(args.executable, args.dyappd, Path(temporary), args.output)


if __name__ == "__main__":
    main()
