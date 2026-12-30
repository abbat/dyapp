"""Bind Android startup samples to the installed Release APK and runtime."""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import subprocess

SPEC = importlib.util.spec_from_file_location(
    "check_startup_budget", Path(__file__).with_name("check-startup-budget.py")
)
assert SPEC is not None and SPEC.loader is not None
budget = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(budget)
FIXTURE = "android-fresh-existing-local-id-loopback-v1"


def write_report(
    apk: Path,
    samples: Path,
    output: Path,
    source: str,
    runner: str,
    runtime: str,
) -> None:
    with apk.open("rb") as stream:
        build = hashlib.file_digest(stream, "sha256").hexdigest()
    report = {
        "platform": "android",
        "source_sha": source,
        "configuration": "Release",
        "build_sha256": build,
        "fixture_sha256": hashlib.sha256(FIXTURE.encode()).hexdigest(),
        "runner": runner,
        "runtime": runtime,
        "profile": "android-release-existing-local-id-loopback",
        "samples": json.loads(samples.read_text()),
    }
    data = json.dumps(report, sort_keys=True).encode()
    budget.series(data, source)
    output.write_bytes(data)


def property_value(name: str) -> str:
    return subprocess.check_output(
        ["adb", "-s", "emulator-5554", "shell", "getprop", name],
        text=True,
    ).strip()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--apk", type=Path, required=True)
    parser.add_argument("--samples", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    image = os.environ.get(
        "DYAPP_EMULATOR_IMAGE", "system-images;android-31;default;x86_64"
    )
    runtime = ";".join(
        (
            image,
            property_value("ro.build.version.release"),
            property_value("ro.build.version.sdk"),
            property_value("ro.product.cpu.abi"),
        )
    )
    write_report(
        args.apk,
        args.samples,
        args.output,
        os.environ["DYAPP_SOURCE_SHA"],
        os.environ["DYAPP_RUNNER_NAME"],
        runtime,
    )


if __name__ == "__main__":
    main()
