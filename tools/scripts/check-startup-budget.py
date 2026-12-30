"""Check the D6 cold-start budget for source-bound native measurements."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re
from typing import NamedTuple

PLATFORMS = {"android", "ios", "macos"}
IDENTITY_FIELDS = (
    "platform",
    "runner",
    "runtime",
    "profile",
    "fixture_sha256",
)
SHA = re.compile(r"[a-f0-9]{40}")
DIGEST = re.compile(r"[a-f0-9]{64}")


class Series(NamedTuple):
    identity: tuple[str, ...]
    build: str
    samples: tuple[int, ...]

    @property
    def median(self) -> int:
        return sorted(self.samples)[4]


def duration(value: object, position: int) -> int:
    if not isinstance(value, dict):
        raise ValueError(f"Missing sample {position}")
    if value.get("warmup") is not (position == 0):
        raise ValueError(f"Unexpected warm-up flag in sample {position}")
    if value.get("previous_process_terminated") is not True:
        raise ValueError(f"Cold launch is unproven in sample {position}")
    start = value.get("process_start_ns")
    ready = value.get("rendered_ready_ns")
    if (
        type(start) is not int
        or type(ready) is not int
        or not 0 <= start < ready
    ):
        raise ValueError(f"Invalid event timestamps in sample {position}")
    return ready - start


def series(data: bytes, source: str) -> Series:
    if not SHA.fullmatch(source):
        raise ValueError("Expected an exact source commit SHA")
    report = json.loads(data)
    if not isinstance(report, dict) or report.get("source_sha") != source:
        raise ValueError("Unexpected report source")
    if report.get("configuration") != "Release":
        raise ValueError("Expected a Release build")
    build = report.get("build_sha256")
    if not isinstance(build, str) or not DIGEST.fullmatch(build):
        raise ValueError("Expected the measured build digest")
    identity: list[str] = []
    for field in IDENTITY_FIELDS:
        entry = report.get(field)
        if not isinstance(entry, str) or not entry.strip():
            raise ValueError(f"Missing measurement identity: {field}")
        identity.append(entry)
    if identity[0] not in PLATFORMS or not DIGEST.fullmatch(identity[-1]):
        raise ValueError("Unknown platform or invalid fixture digest")
    values = report.get("samples")
    if not isinstance(values, list) or len(values) != 10:
        raise ValueError("Expected one warm-up and nine measured starts")
    measured = tuple(duration(value, at) for at, value in enumerate(values))
    return Series(tuple(identity), build, measured[1:])


def compare(baseline: Series, candidate: Series) -> dict[str, int | bool]:
    if baseline.identity != candidate.identity:
        raise ValueError(
            "Baseline and candidate measurement identities differ"
        )
    base, current = baseline.median, candidate.median
    return {
        "baseline_median_ns": base,
        "candidate_median_ns": current,
        "passed": current * 10 <= base * 11,
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", type=Path, required=True)
    parser.add_argument("--baseline-source", required=True)
    parser.add_argument("--baseline-digest", required=True)
    parser.add_argument("--candidate", type=Path, required=True)
    parser.add_argument("--candidate-source", required=True)
    parser.add_argument("--candidate-build", required=True)
    args = parser.parse_args()
    try:
        base = args.baseline.read_bytes()
        if hashlib.sha256(base).hexdigest() != args.baseline_digest:
            raise ValueError(
                "Baseline report differs from the reviewed digest"
            )
        candidate = series(args.candidate.read_bytes(), args.candidate_source)
        if candidate.build != args.candidate_build:
            raise ValueError(
                "Measured candidate build differs from the expected build"
            )
        result = compare(series(base, args.baseline_source), candidate)
    except (OSError, ValueError) as error:
        parser.exit(1, f"FAIL cold-start budget: {error}\n")
    print(json.dumps(result, sort_keys=True))
    if not result["passed"]:
        parser.exit(1, "FAIL cold-start budget: median exceeds 110%\n")


if __name__ == "__main__":
    main()
