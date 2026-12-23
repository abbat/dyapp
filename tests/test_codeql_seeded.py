"""Seeded CodeQL validation requires real findings."""

import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


class CodeQLSeededTests(unittest.TestCase):
    def test_dispatch_seeds_both_mobile_languages_and_checks_sarif(
        self,
    ) -> None:
        workflow = (ROOT / ".github/workflows/codeql.yml").read_text()
        for marker in (
            "type: boolean",
            "default: false",
            "CodeQLSeeded.kt",
            "CodeQLSeeded.swift",
            'ruleId == "java/sensitive-log"',
            'ruleId == "swift/cleartext-logging"',
            "output: ${{ github.workspace }}/build/codeql-results",
        ):
            self.assertIn(marker, workflow)
        upload = "upload: ${{ inputs.seeded && 'never' || 'always' }}"
        for language in ("java-kotlin", "swift"):
            with self.subTest(language=language):
                category = f'category: "/language:{language}"'
                self.assertIn(f"{category}\n          {upload}", workflow)
        self.assertIn("DYApp/CodeQLSeeded.swift", workflow)
        self.assertGreaterEqual(workflow.count("if: ${{ inputs.seeded }}"), 4)

    def test_generated_build_output_is_excluded_from_every_init(self) -> None:
        workflow = (ROOT / ".github/workflows/codeql.yml").read_text()
        config = (ROOT / ".github/codeql/codeql.yml").read_text()
        self.assertIn("paths-ignore:\n  - build\n", config)
        self.assertEqual(
            workflow.count("config-file: .github/codeql/codeql.yml"), 3
        )


if __name__ == "__main__":
    unittest.main()
