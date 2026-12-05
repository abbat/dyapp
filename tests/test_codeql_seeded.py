"""Seeded CodeQL validation requires real findings, not only successful jobs."""

import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


class CodeQLSeededTests(unittest.TestCase):
    def test_dispatch_seeds_both_mobile_languages_and_checks_sarif(self) -> None:
        workflow = (ROOT / ".github/workflows/codeql.yml").read_text()
        for marker in (
            "type: boolean",
            "default: false",
            "CodeQLSeeded.kt",
            "CodeQLSeeded.swift",
            'ruleId == "java-sensitive-log"',
            'ruleId == "swift/cleartext-logging"',
            "output: ${{ github.workspace }}/build/codeql-results",
        ):
            self.assertIn(marker, workflow)
        self.assertIn("DYApp/CodeQLSeeded.swift", workflow)
        self.assertGreaterEqual(workflow.count("if: ${{ inputs.seeded }}"), 4)


if __name__ == "__main__":
    unittest.main()
