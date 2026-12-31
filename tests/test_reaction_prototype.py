from pathlib import Path
import unittest

from prototype_screens import ANDROID, DESKTOP

ROOT = Path(__file__).resolve().parents[1]
STATES = (
    "reaction-aggregates",
    "reaction-picker",
    "reaction-reactors",
    "reaction-pending",
)


class ReactionPrototypeTests(unittest.TestCase):
    def test_inventory_states_and_no_unapproved_shortcut(self) -> None:
        for platform in ("desktop", "android"):
            root = ROOT / "clients" / platform / "prototype"
            script = (root / "reaction-states.js").read_text(encoding="utf-8")
            self.assertIn("['thumbsUp', '👍'", script)
            self.assertIn("['heart', '❤️'", script)
            self.assertIn("['joy', '😂'", script)
            self.assertIn("['openMouth', '😮'", script)
            self.assertIn("['crying', '😢'", script)
            self.assertIn("['foldedHands', '🙏'", script)
            self.assertNotIn("dblclick", script)
            html = (root / "index.html").read_text(encoding="utf-8")
            for state in STATES:
                self.assertIn(state, html)
                self.assertIn(
                    state, DESKTOP if platform == "desktop" else ANDROID
                )
            self.assertIn("reaction-states.js", html)
            self.assertIn(
                "reaction-picker",
                (root / "screen.js").read_text(encoding="utf-8"),
            )

    def test_localized_labels_and_touch_targets(self) -> None:
        strings = (
            ROOT / "clients/desktop/prototype/reaction-strings.js"
        ).read_text(encoding="utf-8")
        for name in (
            "thumbsUp",
            "heart",
            "joy",
            "openMouth",
            "crying",
            "foldedHands",
        ):
            self.assertIn(f"reaction.add.{name}", strings)
            self.assertIn(f"reaction.remove.{name}", strings)
            self.assertIn(f"reaction.name.{name}", strings)
        self.assertIn("Палец вверх", strings)
        self.assertIn("Красное сердце", strings)
        self.assertIn("Сложенные руки", strings)
        for platform in ("desktop", "android"):
            style = (
                ROOT / "clients" / platform / "prototype/style.css"
            ).read_text(encoding="utf-8")
            self.assertIn("min-width: 48px", style)
            self.assertIn("min-height: 48px", style)

    def test_design_and_testing_contracts_name_the_fixture(self) -> None:
        for path in (
            "docs/design/desktop-screens.md",
            "docs/design/mobile-screens.md",
            "docs/testing/ui-testing.md",
        ):
            text = (ROOT / path).read_text(encoding="utf-8")
            self.assertIn("reaction", text)


if __name__ == "__main__":
    unittest.main()
