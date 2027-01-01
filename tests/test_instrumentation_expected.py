"""Primary instrumentation fails closed when declared tests disappear."""

import importlib.util
import io
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "tests/scripts/check-instrumentation-results.py"
SPEC = importlib.util.spec_from_file_location(
    "instrumentation_results", SCRIPT
)
assert SPEC is not None and SPEC.loader is not None
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)
FILTER = "com.dyapp.FilteredTests"
SOURCE = """package com.dyapp

@Ignore
class IgnoredTests {
    @Test fun ignoredClass() {}
}

class ExampleTests {
    @Test fun included() {}
    @Ignore @Test fun ignoredMethod() {}
    @Test fun added() {}
    @Test fun `spaced name`() {}
}

class FilteredTests {
    @Test fun excluded() {}
}
"""
REPORT = """1) included(com.dyapp.ExampleTests)
2) added(com.dyapp.ExampleTests)
3) spaced name(com.dyapp.ExampleTests)
OK (3 tests)
"""


def fixture(root: Path) -> tuple[Path, Path]:
    source = root / "source"
    source.mkdir()
    (source / "ExampleTests.kt").write_text(SOURCE)
    report = root / "instrumentation.txt"
    report.write_text(REPORT)
    return source, report


def run(report: Path, source: Path | None = None) -> None:
    argv = ["check", str(report), "1"]
    if source:
        argv += ["--expected-from-source", str(source), "--not-class", FILTER]
    with patch.object(sys, "argv", argv):
        with patch("sys.stdout", new_callable=io.StringIO):
            MODULE.main()


class InstrumentationExpectedTests(unittest.TestCase):
    def test_parser_applies_exclusions_and_backticks(self) -> None:
        with tempfile.TemporaryDirectory(dir=ROOT / "build") as temporary:
            source, _ = fixture(Path(temporary))
            expected = MODULE.declared_tests(source, FILTER)
        self.assertEqual(
            expected,
            {
                "com.dyapp.ExampleTests#included",
                "com.dyapp.ExampleTests#added",
                "com.dyapp.ExampleTests#spaced name",
            },
        )

    def test_added_source_test_fails_when_missing_from_report(self) -> None:
        with tempfile.TemporaryDirectory(dir=ROOT / "build") as temporary:
            source, report = fixture(Path(temporary))
            report.write_text(
                "1) included(com.dyapp.ExampleTests)\nOK (1 test)\n"
            )
            with self.assertRaisesRegex(RuntimeError, "added"):
                run(report, source)

    def test_missing_report_identity_fails(self) -> None:
        with tempfile.TemporaryDirectory(dir=ROOT / "build") as temporary:
            source, report = fixture(Path(temporary))
            report.write_text(REPORT.replace("2) added", "2) renamed"))
            with self.assertRaisesRegex(RuntimeError, "added"):
                run(report, source)

    def test_filtered_and_ignored_tests_do_not_fail(self) -> None:
        with tempfile.TemporaryDirectory(dir=ROOT / "build") as temporary:
            source, report = fixture(Path(temporary))
            run(report, source)
            self.assertTrue(report.with_suffix(".json").is_file())

    def test_retry_without_source_check_keeps_existing_semantics(self) -> None:
        with tempfile.TemporaryDirectory(dir=ROOT / "build") as temporary:
            _, report = fixture(Path(temporary))
            report.write_text(
                "1) included(com.dyapp.ExampleTests)\nOK (1 test)\n"
            )
            run(report)
            self.assertTrue(report.with_suffix(".json").is_file())


if __name__ == "__main__":
    unittest.main()
