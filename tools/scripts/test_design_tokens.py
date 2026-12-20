"""Offline generation and read-only stale-output regressions."""

import json
from pathlib import Path
import tempfile
import unittest

from design_tokens import COMPOSE, CSS, SOURCE, SWIFT, changed_outputs

BODY = {
    "fontWeight": "Normal",
    "fontSize": 16,
    "lineHeight": 24,
    "letterSpacing": 0.5,
}
HEADLINE = {
    "fontWeight": "Bold",
    "fontSize": 32,
    "lineHeight": 40,
    "letterSpacing": 0,
}
TOKENS = {
    "androidTypography": {"bodyLarge": BODY, "headlineLarge": HEADLINE},
    "iosSpacing": {"compact": 8},
    "desktop": {
        "light": {"--space-2": "8px", "--text": "#1d1d1b"},
        "dark": {"--text": "#ecece8"},
    },
}


class DesignTokensTests(unittest.TestCase):
    def generate(self, root: Path) -> dict[Path, bytes]:
        source = root / SOURCE
        source.parent.mkdir()
        source.write_text(json.dumps(TOKENS), encoding="utf-8")
        expected = [COMPOSE, SWIFT, CSS]
        self.assertEqual(changed_outputs(root, check=True), expected)
        self.assertFalse((root / COMPOSE).exists())
        self.assertEqual(changed_outputs(root, check=False), expected)
        return {path: (root / path).read_bytes() for path in expected}

    def test_offline_generations_preserve_platform_values(self) -> None:
        with (
            tempfile.TemporaryDirectory(dir="build") as first,
            tempfile.TemporaryDirectory(dir="build") as second,
        ):
            left = self.generate(Path(first).resolve())
            right = self.generate(Path(second).resolve())
        self.assertEqual(left, right)
        self.assertIn(b"fontSize = 16.sp", left[COMPOSE])
        self.assertIn(b"lineHeight = 40.sp", left[COMPOSE])
        self.assertIn(b"letterSpacing = 0.5.sp", left[COMPOSE])
        self.assertIn(b"static let compact: CGFloat = 8", left[SWIFT])
        self.assertIn(b"--space-2: 8px;", left[CSS])
        self.assertEqual(left[CSS].count(b"--text: #ecece8;"), 2)

    def test_check_reports_edited_output_without_rewriting(self) -> None:
        with tempfile.TemporaryDirectory(dir="build") as directory:
            root = Path(directory).resolve()
            self.generate(root)
            self.assertEqual(changed_outputs(root, check=True), [])
            edited = root / CSS
            edited.write_bytes(b"edited")
            self.assertEqual(changed_outputs(root, check=True), [CSS])
            self.assertEqual(edited.read_bytes(), b"edited")


if __name__ == "__main__":
    unittest.main()
