#!/usr/bin/env python3
"""Require a reviewed safety reason for every dynamic SQL format call."""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SOURCES = (ROOT / "rust/bootstrap/src", ROOT / "rust/client/src")
SQL = re.compile(
    r"^\s*(?:SELECT|INSERT|UPDATE|DELETE|CREATE|ALTER|DROP|PRAGMA|"
    r"EXPLAIN|WITH)\b",
    re.IGNORECASE,
)
FORMAT = re.compile(
    r'format!\s*\(\s*"((?:\\.|[^"\\])*)"',
    re.DOTALL,
)
CONTRACT = "docs/development/code-quality.md#sql"


def source_files() -> list[Path]:
    return [
        path
        for root in SOURCES
        for path in root.rglob("*.rs")
        if "tests" not in path.parts
        and path.name != "tests.rs"
        and not path.name.endswith("_tests.rs")
    ]


def findings(path: Path, text: str) -> list[str]:
    result = []
    for match in FORMAT.finditer(text):
        statement = match.group(1)
        if not SQL.match(statement):
            continue
        preceding = text[: match.start()].splitlines()[-4:]
        if any("sql-format:" in line for line in preceding):
            continue
        line = text.count("\n", 0, match.start()) + 1
        summary = " ".join(statement.split())[:100]
        result.append(
            f"{path.relative_to(ROOT)}:{line}: unreviewed dynamic SQL: "
            f"{summary}; add a sql-format reason or bind values ({CONTRACT})"
        )
    return result


def main() -> int:
    errors = [
        error
        for path in source_files()
        for error in findings(path, path.read_text())
    ]
    for error in errors:
        print(error)
    if errors:
        return 1
    print("OK sql-format")
    return 0


if __name__ == "__main__":
    sys.exit(main())
