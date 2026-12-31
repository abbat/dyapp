import importlib.util
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "ui_copy", ROOT / "tests/scripts/check-ui-copy.py"
)
assert SPEC is not None and SPEC.loader is not None
CHECK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECK)


def entry(
    text: str, *, key: str = "notice.text", language: str = "en"
) -> dict[str, str]:
    return {
        "source": "desktop",
        "language": language,
        "key": key,
        "text": text,
    }


class UiCopy(unittest.TestCase):
    def test_reviewed_button_and_sentence_pass(self) -> None:
        entries = [
            entry("Create ID", key="action.create"),
            entry("Open release page", key="updates.open"),
            entry("Создать ID", key="action.create", language="ru"),
            entry("Your Peer ID"),
            entry("Chats could not be loaded. Your saved messages remain."),
            entry("Back to Chats", key="chats.back"),
            entry("Опубликовать", key="publish.confirm", language="ru"),
            entry("Yes", key="profile.value.pets.Yes"),
            entry("checking…", key="network.row.checking"),
        ]
        self.assertEqual(CHECK.copy_errors(entries), [])

    def test_ok_and_non_glossary_synonym_fail(self) -> None:
        entries = [
            entry("OK", key="action.confirm"),
            entry("My identity"),
            entry("Ready!"),
        ]
        found = CHECK.violations(entries)
        self.assertTrue(any("button-word" in key for key in found))
        self.assertTrue(any("glossary" in key for key in found))
        self.assertTrue(any("punctuation" in key for key in found))

    def test_button_verb_sentence_case_and_length_fail(self) -> None:
        entries = [
            entry("Release page", key="action.open"),
            entry("Create A Profile", key="action.create"),
            entry("x" * 321),
        ]
        found = CHECK.violations(entries)
        self.assertTrue(any("button-verb" in key for key in found))
        self.assertTrue(any("sentence-case" in key for key in found))
        self.assertTrue(any("length" in key for key in found))

    def test_budget_only_shrinks(self) -> None:
        entries = [entry("Release page", key="action.open")]
        exception = "desktop:en:action.open:button-verb"
        self.assertEqual(CHECK.copy_errors(entries, {exception}), [])
        self.assertIn(
            "stale UI copy exception",
            CHECK.copy_errors([], {exception})[0],
        )


if __name__ == "__main__":
    unittest.main()
