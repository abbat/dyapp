#!/usr/bin/env python3
"""Validate C1/C2 completeness locally or in CI without beads in CI."""

import argparse
import csv
import io
import json
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
STATUSES = {
    "mitigated",
    "accepted",
    "open",
    "not-applicable",
    "out-of-profile",
}
COMPONENTS = {
    "identity-profile",
    "messaging",
    "p2p",
    "bootstrap",
    "clients",
    "release",
}
PATH_LINK = re.compile(
    r"(?<![\w./-])((?:docs|rust|tests|clients|tools|\.github)/"
    r"[A-Za-z0-9_./@+-]+)"
)
CATEGORIES = {
    "spoofing",
    "tampering",
    "repudiation",
    "information-disclosure",
    "denial-of-service",
    "elevation-of-privilege",
    "linkability",
    "identifiability",
    "non-repudiation",
    "detectability",
    "disclosure-of-information",
    "unawareness",
    "non-compliance",
}


def rows(text: str) -> list[dict[str, str]]:
    return list(csv.DictReader(io.StringIO(text)))


def check_paths(item: dict[str, str]) -> None:
    if item["status"] not in {"mitigated", "accepted"}:
        return
    for match in PATH_LINK.finditer(item["evidence"]):
        candidate = match.group(1).rstrip(".,;:()[]\"'").split("#", 1)[0]
        if not (ROOT / candidate).exists():
            raise ValueError(f"missing evidence file: {candidate}")


def common(items: list[dict[str, str]], keys: set[str]) -> None:
    for item in items:
        if not set(item) == keys:
            raise ValueError(
                f"wrong security evidence columns: {sorted(item)}"
            )
        status = item["status"]
        evidence = item["evidence"].strip()
        if status not in STATUSES:
            raise ValueError(f"invalid status {status!r}: {item}")
        if not evidence:
            raise ValueError(f"missing evidence: {item}")
        if status == "open" and not evidence.startswith("tracker:"):
            raise ValueError(f"open cell has no tracker alias: {item}")
        if status == "mitigated" and not any(
            root in evidence
            for root in (
                "docs/",
                "rust/",
                "tests/",
                "clients/",
                "tools/",
                ".github/",
            )
        ):
            raise ValueError(f"mitigated cell has no source link: {item}")
        check_paths(item)


def controls(text: str) -> None:
    items = rows(text)
    keys = {"id", "scope", "level", "title", "status", "evidence"}
    common(items, keys)
    identities = [item["id"] for item in items]
    if len(items) != 88 or len(set(identities)) != len(identities):
        raise ValueError("control catalogue must contain 88 unique rows")
    for item in items:
        if (item["status"] == "out-of-profile") != (
            item["id"].startswith("MASVS-RESILIENCE-")
        ):
            raise ValueError(f"invalid out-of-profile row: {item['id']}")


def matrix(text: str) -> None:
    items = rows(text)
    keys = {"component", "category", "status", "evidence"}
    common(items, keys)
    cells = {(item["component"], item["category"]) for item in items}
    expected = {
        (component, category)
        for component in COMPONENTS
        for category in CATEGORIES
    }
    if cells != expected or len(items) != len(expected):
        raise ValueError(
            f"threat matrix mismatch: missing={sorted(expected - cells)}, "
            f"unexpected={sorted(cells - expected)}, rows={len(items)}"
        )


def aliases(*texts: str) -> set[str]:
    result = set()
    for text in texts:
        for item in rows(text):
            if item["status"] == "open":
                result.add(item["evidence"].removeprefix("tracker:"))
    return result


def check_tracker(expected: set[str]) -> None:
    output = subprocess.run(
        ["bd", "list", "--all", "--json"],
        check=True,
        capture_output=True,
        timeout=30,
    ).stdout
    beads = json.loads(output)
    active = {
        item.get("external_ref")
        for item in beads
        if item.get("status") != "closed" and item.get("external_ref")
    }
    missing = expected - active
    if missing:
        raise ValueError(f"open cells lack active beads: {sorted(missing)}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--raw", action="store_true")
    parser.add_argument("--tracker", action="store_true")
    args = parser.parse_args()
    control_text = (ROOT / "docs/security/controls.csv").read_text()
    matrix_text = (ROOT / "docs/security/threat-matrix.csv").read_text()
    try:
        controls(control_text)
        matrix(matrix_text)
        if args.tracker:
            check_tracker(aliases(control_text, matrix_text))
    except (
        OSError,
        ValueError,
        TypeError,
        subprocess.SubprocessError,
    ) as error:
        print(f"security evidence failed: {error}", file=sys.stderr)
        return 1
    print("OK security evidence")
    return 0


if __name__ == "__main__":
    sys.exit(main())
