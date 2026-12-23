"""Positive and negative fixtures for design-token ownership."""

from pathlib import Path
import tempfile
import unittest

from check_design_token_policy import policy_errors

ROOT = Path(__file__).resolve().parents[2]


class DesignTokenPolicyTests(unittest.TestCase):
    def write(self, root: Path, name: str, text: str) -> Path:
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        return path

    def test_current_production_sources_have_no_unowned_shared_literals(
        self,
    ) -> None:
        self.assertEqual(policy_errors(ROOT), [])

    def test_android_rejects_raw_color_spacing_and_typography(self) -> None:
        with tempfile.TemporaryDirectory(dir="build") as directory:
            root = Path(directory)
            path = self.write(
                root,
                "clients/android/app/src/main/kotlin/com/dyapp/Screen.kt",
                "Color(0xFF010203)\n8.dp\nfontSize = 16.sp\n",
            )
            self.assertEqual(len(policy_errors(root)), 3)
            self.assertEqual(
                path.read_text(), "Color(0xFF010203)\n8.dp\nfontSize = 16.sp\n"
            )

    def test_generated_android_and_component_geometry_are_accepted(
        self,
    ) -> None:
        with tempfile.TemporaryDirectory(dir="build") as directory:
            root = Path(directory)
            self.write(
                root,
                "clients/android/app/src/main/kotlin/com/dyapp/Spacing.kt",
                "val compact = 8.dp\n",
            )
            self.write(
                root,
                (
                    "clients/android/app/src/main/kotlin/com/dyapp/"
                    "ChatPhotoBubble.kt"
                ),
                "Modifier.blur(24.dp).heightIn(min = 48.dp)\n",
            )
            self.assertEqual(policy_errors(root), [])

    def test_apple_rejects_only_raw_shared_spacing(self) -> None:
        with tempfile.TemporaryDirectory(dir="build") as directory:
            root = Path(directory)
            self.write(
                root,
                "clients/ios/DYApp/Chat.swift",
                "VStack(spacing: 8) {}\n",
            )
            self.write(
                root,
                "clients/ios/DYApp/Photo.swift",
                "Color.secondary\n.frame(width: 44, height: 44)\n",
            )
            errors = policy_errors(root)
            self.assertEqual(len(errors), 1)
            self.assertIn("Chat.swift:1", errors[0])

    def test_desktop_allows_known_scrim_and_generated_colors_only(
        self,
    ) -> None:
        with tempfile.TemporaryDirectory(dir="build") as directory:
            root = Path(directory)
            self.write(
                root,
                "clients/desktop/ui/shell.css",
                "box-shadow: 0 6px 24px #0003;\nbackground: #010203;\n",
            )
            self.write(
                root,
                "clients/desktop/ui/design-tokens.css",
                ":root { --text: #010203; }\n",
            )
            errors = policy_errors(root)
            self.assertEqual(len(errors), 1)
            self.assertIn("shell.css:2", errors[0])


if __name__ == "__main__":
    unittest.main()
