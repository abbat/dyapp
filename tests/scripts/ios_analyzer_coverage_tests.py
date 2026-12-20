"""Check the compiler argument inventory used by iOS analysis."""

from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "tests/scripts/check-ios-analyzer-coverage.py"


class IosAnalyzerCoverage(unittest.TestCase):
    def setUp(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        temporary = tempfile.TemporaryDirectory(dir=build)
        self.addCleanup(temporary.cleanup)
        root = Path(temporary.name)
        self.sources = root / "iOS app"
        self.sources.mkdir()
        self.derived = root / "DerivedData"
        self.derived.mkdir()
        self.log = root / "build.log"
        self.first = self.sources / "First.swift"
        self.second = self.sources / "Second.swift"
        for source in (self.first, self.second):
            source.write_text("", encoding="utf-8")

    def verify(
        self, log: str, diagnostic: str = ""
    ) -> subprocess.CompletedProcess[str]:
        self.log.write_text(log, encoding="utf-8")
        analyzer_log = self.log.with_name("analyzer.log")
        analyzer_log.write_text(diagnostic, encoding="utf-8")
        return subprocess.run(
            [
                sys.executable,
                "-B",
                str(SCRIPT),
                str(self.log),
                str(self.derived),
                str(self.sources),
                str(analyzer_log),
            ],
            capture_output=True,
            text=True,
            timeout=10,
            check=False,
        )

    def test_app_and_response_arguments_cover_all_sources(self) -> None:
        response = self.derived / "Sources.SwiftFileList"
        response.write_text(f"{self.first}\n", encoding="utf-8")
        compiler = "/xcode/usr/bin/swiftc -module-name DYApp"
        result = self.verify(f'{compiler} @{response} "{self.second}"\n')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("2 source files", result.stdout)

    def test_summary_mentions_and_test_module_are_insufficient(self) -> None:
        result = self.verify(
            f'/xcode/usr/bin/swiftc -module-name DYApp "{self.first}"\n'
            f'/xcode/usr/bin/swiftc -module-name DYAppTests "{self.second}"\n'
            f"SwiftCompile normal arm64 {self.second}\n"
        )
        self.assertEqual(result.returncode, 1)
        self.assertIn(
            "Missing iOS app compiler arguments: Second.swift", result.stderr
        )

    def test_complete_arguments_do_not_hide_skipped_rules(self) -> None:
        compiler = "/xcode/usr/bin/swiftc -module-name DYApp"
        log = f'{compiler} "{self.first}" "{self.second}"\n'
        issues = (
            "Cannot index file",
            "Cannot open or read file",
            "Cannot get cursor info from file",
            "Attempted to lint file",
        )
        for issue in issues:
            for rule in ("unused_declaration", "unused_import"):
                with self.subTest(issue=issue, rule=rule):
                    result = self.verify(
                        log,
                        f"warning: {issue} at path 'Second.swift'"
                        f" within '{rule}' rule.",
                    )
                    self.assertEqual(result.returncode, 1)
                    self.assertIn("Rule evaluation was skipped", result.stderr)

    def test_external_response_is_refused(self) -> None:
        result = self.verify(
            f'/xcode/usr/bin/swiftc -module-name DYApp "@{self.first}"\n'
        )
        self.assertEqual(result.returncode, 1)
        self.assertIn(
            "Compiler response is outside DerivedData", result.stderr
        )
