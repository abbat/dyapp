#!/usr/bin/env python3
"""Require a reviewed safety reason for every dynamic SQL format call."""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SOURCES = (ROOT / "rust/bootstrap/src", ROOT / "rust/client/src")
SQL = re.compile(
    r"(?:SELECT|INSERT|UPDATE|DELETE|CREATE|ALTER|DROP|PRAGMA|EXPLAIN|WITH|"
    r"REPLACE|VACUUM|REINDEX|ANALYZE|ATTACH|DETACH)\b",
    re.IGNORECASE | re.DOTALL,
)
SQL_PREFIX = re.compile(r"\s+|--[^\n]*\n|/\*.*?\*/", re.DOTALL)
FORMAT = re.compile(
    r"\bformat!\s*[(\[{]\s*(?:concat!\s*[(\[{]\s*)?"
    r'(?:"(?P<quoted>(?:\\.|[^"\\])*)"|r(?P<hashes>#{0,255})"'
    r'(?P<raw>.*?)"(?P=hashes))',
    re.DOTALL,
)
REVIEW = re.compile(r"^\s*//\s*sql-format:\s*\S")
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
    reviewed_through = 0
    for match in FORMAT.finditer(text):
        statement = match["quoted"] or match["raw"] or ""
        start = 0
        while prefix := SQL_PREFIX.match(statement, start):
            start = prefix.end()
        if not SQL.match(statement, start):
            continue
        preceding = text[reviewed_through : match.start()].splitlines()[-4:]
        reviewed_through = match.end()
        if any(REVIEW.match(line) for line in preceding):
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
