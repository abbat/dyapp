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


REQUIRED_JOURNEYS = {
    "Forward a received message into a separate conversation",
    "Save a received sticker pack and send a sticker back",
    "Open a profile shared in chat",
    "Publish a profile and receive signed readback",
    "Recover a saved network draft after restart",
    "Find a verified profile through the local node",
    "Open a viewer’s profile from received views",
    "Return an incoming like and open the matched chat",
    "Block a contact from an open chat",
    "Edit and delete a sent message and observe the change on the peer",
    "Open a first-message request and deliver a reply to the sender",
    "Keep identity hidden at startup until the correct PIN is entered",
}


def swift_test_exists(directory: Path, suite: str, method: str) -> bool:
    declaration = r"(?m)^(?=(?:final )?class |extension )"
    owner = rf"(?:final )?(?:class|extension) {suite}\b"
    if not method.startswith("test"):
        return False
    test = rf"(?m)^[ \t]*func {method}\("
    # XCTest reports the suite name for methods declared in extensions.
    for source in directory.rglob("*.swift"):
        contents = source.read_text(encoding="utf-8")
        for block in re.split(declaration, contents):
            if re.match(owner, block) and re.search(test, block):
                return True
    return False


def native_test_exists(
    directory: Path, suffix: str, keyword: str, suite: str, method: str
) -> bool:
    if suffix == "swift":
        return swift_test_exists(directory, suite, method)
    test = rf"(?m)^[ \t]*@Test\s+(?:public )?{keyword} {method}\("
    return any(
        re.search(test, source.read_text(encoding="utf-8"))
        for source in directory.rglob(f"{suite}.{suffix}")
    )


def mapping_errors(table: str) -> list[str]:
    errors = []
    seen: set[str] = set()
    runner = "\n".join(
        (ROOT / "tests/scripts" / name).read_text(encoding="utf-8")
        for name in ("desktop-smoke.py", "desktop_smoke_native.py")
    )
    for row in table.splitlines()[2:]:
        journey, android, ios, desktop = [
            cell.strip() for cell in row.strip("|").split("|")
        ]
        if journey in seen:
            errors.append(f"{journey}: duplicate journey")
        seen.add(journey)
        for cell, (directory, suffix, keyword) in zip(
            (android, ios), SOURCES, strict=True
        ):
            symbol = re.fullmatch(r"`(\w+)\.(\w+)`", cell)
            if symbol is None:
                errors.append(f"{journey}: missing {suffix} mapping")
                continue
            suite, method = symbol.groups()
            exists = native_test_exists(
                directory, suffix, keyword, suite, method
            )
            if not exists:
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
    errors.extend(
        f"{journey}: missing journey"
        for journey in sorted(REQUIRED_JOURNEYS - seen)
    )
    errors.extend(
        f"{journey}: unexpected journey"
        for journey in sorted(seen - REQUIRED_JOURNEYS)
    )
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

    def test_missing_journey_row_fails(self) -> None:
        table = "\n".join(
            row for row in self.table.splitlines() if "correct PIN" not in row
        )
        self.assertIn("missing journey", "\n".join(mapping_errors(table)))

    def test_orphan_journey_with_valid_mappings_fails(self) -> None:
        row = self.table.splitlines()[2]
        orphan = row.replace(
            "Publish a profile and receive signed readback", "Orphan journey"
        )
        self.assertIn(
            "Orphan journey: unexpected journey",
            mapping_errors(f"{self.table}\n{orphan}"),
        )

    def test_android_helper_is_not_an_instrumentation_test(self) -> None:
        known = (
            "TwoPeerChatTests.aRequestOpensFromItsRowAndTheReplyReachesThePeer"
        )
        helper = "TwoPeerChatTests.reopenSharedCard"
        self.assertIn(
            f"unknown native test {helper}",
            "\n".join(mapping_errors(self.table.replace(known, helper))),
        )

    def test_missing_and_orphan_mappings_fail(self) -> None:
        known = "`AppLockUITests.testPinLocksEveryStart`"
        for replacement, message in (
            ("", "missing swift mapping"),
            ("`AppLockUITests.testMissingJourney`", "unknown native test"),
            ("`ChatsUITests.testPinLocksEveryStart`", "unknown native test"),
        ):
            with self.subTest(replacement=replacement):
                self.assertIn(
                    message,
                    "\n".join(
                        mapping_errors(self.table.replace(known, replacement))
                    ),
                )
