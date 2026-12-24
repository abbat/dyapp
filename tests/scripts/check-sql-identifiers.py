#!/usr/bin/env python3
"""Require backtick quoting for SQLite identifiers in Rust SQL strings."""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SOURCES = (ROOT / "rust/bootstrap/src", ROOT / "rust/client/src")
CONTRACT = "docs/development/code-quality.md#sql"
SQL = re.compile(
    r"(?:SELECT|INSERT|UPDATE|DELETE|CREATE|ALTER|DROP|EXPLAIN|WITH|REPLACE)"
    r"\b",
)
SQL_PREFIX = re.compile(r"\s+|--[^\n]*\n|/\*.*?\*/", re.DOTALL)
STRING = re.compile(
    r'"(?P<quoted>(?:\\.|[^"\\])*)"|r(?P<hashes>#{0,255})"'
    r'(?P<raw>.*?)"(?P=hashes)',
    re.DOTALL,
)
IGNORED = re.compile(
    r"`[^`]*`|[xX]'(?:''|[^'])*'|'(?:''|[^'])*'|\{[^{}\n]*\}"
    r"|--[^\n]*|/\*.*?\*/|\?[0-9]*|\b\d+(?:\.\d+)?\b",
    re.DOTALL,
)
WORD = re.compile(r"[A-Za-z_][A-Za-z0-9_$]*")
KEYWORDS = {
    "ABORT",
    "ACTION",
    "ADD",
    "AFTER",
    "ALL",
    "ALTER",
    "ALWAYS",
    "ANALYZE",
    "AND",
    "AS",
    "ASC",
    "ATTACH",
    "AUTOINCREMENT",
    "BEFORE",
    "BEGIN",
    "BETWEEN",
    "BY",
    "CASCADE",
    "CASE",
    "CAST",
    "CHECK",
    "COLLATE",
    "COLUMN",
    "COMMIT",
    "CONFLICT",
    "CONSTRAINT",
    "CREATE",
    "CROSS",
    "CURRENT",
    "CURRENT_DATE",
    "CURRENT_TIME",
    "CURRENT_TIMESTAMP",
    "DATABASE",
    "DEFAULT",
    "DEFERRABLE",
    "DEFERRED",
    "DELETE",
    "DESC",
    "DETACH",
    "DISTINCT",
    "DO",
    "DROP",
    "EACH",
    "ELSE",
    "END",
    "ESCAPE",
    "EXCEPT",
    "EXCLUDE",
    "EXCLUSIVE",
    "EXISTS",
    "EXPLAIN",
    "FAIL",
    "FILTER",
    "FIRST",
    "FOLLOWING",
    "FOR",
    "FOREIGN",
    "FROM",
    "FULL",
    "GENERATED",
    "GLOB",
    "GROUP",
    "GROUPS",
    "HAVING",
    "IF",
    "IGNORE",
    "IMMEDIATE",
    "IN",
    "INDEX",
    "INDEXED",
    "INITIALLY",
    "INNER",
    "INSERT",
    "INSTEAD",
    "INTERSECT",
    "INTO",
    "IS",
    "ISNULL",
    "JOIN",
    "KEY",
    "LAST",
    "LEFT",
    "LIKE",
    "LIMIT",
    "MATCH",
    "MATERIALIZED",
    "NATURAL",
    "NO",
    "NOT",
    "NOTHING",
    "NOTNULL",
    "NULL",
    "NULLS",
    "OF",
    "OFFSET",
    "ON",
    "OR",
    "ORDER",
    "OTHERS",
    "OUTER",
    "OVER",
    "PARTITION",
    "PLAN",
    "PRAGMA",
    "PRECEDING",
    "PRIMARY",
    "QUERY",
    "RAISE",
    "RANGE",
    "RECURSIVE",
    "REFERENCES",
    "REGEXP",
    "REINDEX",
    "RELEASE",
    "RENAME",
    "REPLACE",
    "RESTRICT",
    "RETURNING",
    "RIGHT",
    "ROLLBACK",
    "ROW",
    "ROWS",
    "SAVEPOINT",
    "SELECT",
    "SET",
    "TABLE",
    "TEMP",
    "TEMPORARY",
    "THEN",
    "TIES",
    "TO",
    "TRANSACTION",
    "TRIGGER",
    "UNBOUNDED",
    "UNION",
    "UNIQUE",
    "UPDATE",
    "USING",
    "VACUUM",
    "VALUES",
    "VIEW",
    "VIRTUAL",
    "WHEN",
    "WHERE",
    "WINDOW",
    "WITH",
    "WITHOUT",
    "BLOB",
    "INTEGER",
    "REAL",
    "TEXT",
    "TRUE",
    "FALSE",
    "STRICT",
    "ROWID",
    "BINARY",
    "NOCASE",
    "RTRIM",
}


def source_files() -> list[Path]:
    return [
        path
        for root in SOURCES
        for path in root.rglob("*.rs")
        if "tests" not in path.parts
        and path.name != "tests.rs"
        and not path.name.endswith("_tests.rs")
    ]


def is_grammar_token(visible: str, match: re.Match[str]) -> bool:
    if match.group().upper() in KEYWORDS:
        return True
    if re.search(r"\bPRAGMA\s+$", visible[: match.start()], re.IGNORECASE):
        return True
    return visible[match.end() :].lstrip().startswith("(")


def findings(path: Path, text: str) -> list[str]:
    result = []
    for literal in STRING.finditer(text):
        statement = literal["quoted"] or literal["raw"] or ""
        start = 0
        while prefix := SQL_PREFIX.match(statement, start):
            start = prefix.end()
        if not SQL.match(statement, start):
            continue
        visible = IGNORED.sub(
            lambda match: " " * len(match.group()), statement
        )
        for match in WORD.finditer(visible):
            word = match.group()
            if is_grammar_token(visible, match):
                continue
            line = text.count("\n", 0, literal.start() + match.start()) + 1
            result.append(
                f"{path.relative_to(ROOT)}:{line}: unquoted SQLite identifier "
                f"`{word}`; use backticks ({CONTRACT})"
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
    print("OK sql-identifiers")
    return 0


if __name__ == "__main__":
    sys.exit(main())
