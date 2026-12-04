"""Verify that release journey mappings refer to existing native tests."""

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DOC = ROOT / "docs/testing/ui-testing.md"
SOURCES = (
    (ROOT / "clients/android/app/src/androidTest", "kt", "fun"),
    (ROOT / "clients/ios/UITests", "swift", "func"),
)


def mapping_errors(table: str) -> list[str]:
    errors = []
    runner = (ROOT / "tests/scripts/desktop-smoke.py").read_text(
        encoding="utf-8"
    )
    for row in table.splitlines()[2:]:
        journey, android, ios, desktop = [
            cell.strip() for cell in row.strip("|").split("|")
        ]
        for cell, (directory, suffix, keyword) in zip(
            (android, ios), SOURCES, strict=True
        ):
            symbol = re.fullmatch(r"`(\w+)\.(\w+)`", cell)
            if symbol is None:
                errors.append(f"{journey}: missing {suffix} mapping")
                continue
            suite, method = symbol.groups()
            files = list(directory.rglob(f"{suite}.{suffix}"))
            if not any(
                re.search(
                    rf"\b{keyword} {method}\(",
                    source.read_text(encoding="utf-8"),
                )
                for source in files
            ):
                errors.append(
                    f"{journey}: unknown native test {suite}.{method}"
                )
        if desktop.startswith("Excluded. ") and desktop[10:].strip():
            continue
        steps = re.findall(r"`([a-z][a-z-]+)`", desktop)
        if not steps:
            errors.append(f"{journey}: missing desktop mapping")
        for step in steps:
            if f'"{step}"' not in runner:
                errors.append(f"{journey}: unknown desktop step {step}")
    return errors


class ReleaseJourneys(unittest.TestCase):
    def setUp(self) -> None:
        self.table = (
            DOC.read_text(encoding="utf-8")
            .split("## Release journey test map\n\n", 1)[1]
            .split("\n\n", 1)[0]
        )

    def test_release_journeys_reference_native_tests(self) -> None:
        self.assertGreater(len(self.table.splitlines()), 2)
        self.assertEqual(mapping_errors(self.table), [])

    def test_missing_and_orphan_mappings_fail(self) -> None:
        known = "`AppLockUITests.testPinLocksEveryStart`"
        for replacement, message in (
            ("", "missing swift mapping"),
            ("`AppLockUITests.testMissingJourney`", "unknown native test"),
        ):
            with self.subTest(replacement=replacement):
                self.assertIn(
                    message,
                    "\n".join(
                        mapping_errors(self.table.replace(known, replacement))
                    ),
                )
