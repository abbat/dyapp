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
ADVISORY_SOURCES = (
    (ROOT / "clients/android", "kt", "fun"),
    (ROOT / "clients/ios", "swift", "func"),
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


PEOPLE_SETTINGS_TEST = (
    "PeopleSettingsUITests."
    "testContactListsRetainRowsOnFailureAndStayWithTheirOwner"
)
PROMOTED_IOS = {
    "Manage the blocked contact list": PEOPLE_SETTINGS_TEST,
    "Restore a passed contact from Settings": PEOPLE_SETTINGS_TEST,
    "Browse and manage the saved sticker collection": (
        "ChatsUITests.testSavedStickerFileImportSurvivesRelaunch"
    ),
}
PROMOTED_DESKTOP = {
    "Show and acknowledge the identity persistence notice": (
        "corrupt-pointer-pick",
        "pick-restart",
    ),
    "Edit canonical profile interests without unrelated data loss": (
        "profile-save",
        "profile-restart",
    ),
    "Add, reorder and remove profile photos": (
        "profile-save",
        "profile-backup-restore",
        "profile-restart",
    ),
    "Cancel a superseded search without changing its successor": (
        "mixed-add",
        "readd",
    ),
    (
        "Search the complete saved-profile collection "
        "(Desktop also verifies the local contact name)"
    ): ("saved-profile-pagination",),
    "Save a private favorite without creating a public like": (
        "private-contact-save",
        "private-contact-clear",
        "private-contact-untouched",
    ),
    "Save and clear a private contact note": (
        "private-contact-save",
        "private-contact-clear",
        "private-contact-untouched",
    ),
    "Show and acknowledge a verified contact's new device": (
        "device-notice-baseline",
        "device-notice-ack",
        "device-notice-reopen",
    ),
    "Persist and clear the media cache budget": (
        "media-cache-configure",
        "media-cache-clear",
        "media-cache-reopen",
    ),
}


EPIC_JOURNEYS = {
    "Finish iOS v0.0.1 with Android parity and shared core": (
        "Publish a profile and receive signed readback",
        "Find a verified profile through the local node",
        "Open a first-message request and deliver a reply to the sender",
    ),
    "Bootstrap node: a working, tested network node on Linux": (),
    "Epic: network names for independent networks": (
        "Recover a saved network draft after restart",
        "Find a verified profile through the local node",
    ),
    "First client release: core scenarios in all five apps": (
        "Publish a profile and receive signed readback",
        "Open a first-message request and deliver a reply to the sender",
        "Edit and delete a sent message and observe the change on the peer",
    ),
    "Likes and matches as private P2P messages": (
        "Return an incoming like and open the matched chat",
    ),
    "Practices D: product and UX": (),
    "Close bootstrap test-coverage gaps found by the edge-case audit": (),
    "Practices A: agent process and flow": (),
    "Practices C: security assurance": (),
    "Delete and edit messages": (
        "Edit and delete a sent message and observe the change on the peer",
    ),
    "Practices B: hidden quality debt": (),
    "Finish bootstrap v0.0.1 manuals and operator-facing design": (),
}


def swift_test_exists(directory: Path, suite: str, method: str) -> bool:
    declaration = r"(?m)^[ \t]*(?=(?:final )?class |extension )"
    owner = rf"[ \t]*(?:final )?(?:class|extension) {suite}\b"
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
        for name in ("desktop-smoke.py", "desktop-smoke-native.py")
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


def advisory_native_errors(
    scenario: str, cell: str, source: tuple[Path, str, str]
) -> list[str]:
    if cell == "Missing" or cell.startswith("Excluded. "):
        return []
    directory, suffix, keyword = source
    symbol = re.fullmatch(r"`(\w+)\.(\w+)`", cell)
    if symbol is None:
        return [f"{scenario}: invalid {suffix} advisory mapping"]
    suite, method = symbol.groups()
    if native_test_exists(directory, suffix, keyword, suite, method):
        return []
    return [f"{scenario}: unknown native test {suite}.{method}"]


def advisory_desktop_errors(
    scenario: str, cell: str, runner: str
) -> list[str]:
    if cell == "Missing" or cell.startswith("Excluded. "):
        return []
    steps = re.findall(r"`([a-z][a-z0-9-]+)`", cell)
    if not steps:
        return [f"{scenario}: missing desktop advisory mapping"]
    return [
        f"{scenario}: unknown desktop step {step}"
        for step in steps
        if f'"{step}"' not in runner
    ]


def advisory_mapping_errors(table: str) -> list[str]:
    errors = []
    runner = "\n".join(
        (ROOT / "tests/scripts" / name).read_text(encoding="utf-8")
        for name in ("desktop-smoke.py", "desktop-smoke-native.py")
    )
    for row in table.splitlines()[2:]:
        cells = [cell.strip() for cell in row.strip("|").split("|")]
        if len(cells) != 4:
            errors.append("Malformed advisory parity row")
            continue
        scenario = cells[0]
        for cell, source in zip(cells[1:3], ADVISORY_SOURCES, strict=True):
            errors.extend(advisory_native_errors(scenario, cell, source))
        errors.extend(advisory_desktop_errors(scenario, cells[3], runner))
    return errors


def promoted_mapping_errors(table: str) -> list[str]:
    rows: dict[str, list[list[str]]] = {}
    for row in table.splitlines()[2:]:
        cells = [cell.strip() for cell in row.strip("|").split("|")]
        if len(cells) == 4:
            rows.setdefault(cells[0], []).append(cells)

    errors = []
    required = (
        (
            "iOS",
            2,
            {scenario: (symbol,) for scenario, symbol in PROMOTED_IOS.items()},
        ),
        ("Desktop", 3, PROMOTED_DESKTOP),
    )
    for platform, index, required_cells in required:
        for scenario, references in required_cells.items():
            matches = rows.get(scenario, [])
            if len(matches) != 1:
                errors.append(
                    f"{scenario}: expected one promoted {platform} row"
                )
                continue
            cell = matches[0][index]
            actual = set(re.findall(r"`([^`]+)`", cell))
            missing = set(references) - actual
            if cell == "Missing" or cell.startswith("Excluded. ") or missing:
                expected = ", ".join(sorted(missing or references))
                errors.append(
                    f"{scenario}: missing {platform} evidence {expected}"
                )
    return errors


def epic_mapping_errors(
    epic: str, disposition: str, evidence: str
) -> list[str]:
    expected = EPIC_JOURNEYS.get(epic)
    if expected is None:
        return []
    if not expected:
        return (
            []
            if disposition == "Excluded." and evidence.strip()
            else [f"{epic}: exclusion needs a reason"]
        )
    errors = []
    if disposition != "Covered.":
        errors.append(f"{epic}: missing coverage disposition")
    for journey in expected:
        if journey not in REQUIRED_JOURNEYS:
            errors.append(f"{epic}: unknown journey {journey}")
        elif journey not in evidence:
            errors.append(f"{epic}: missing journey {journey}")
    return errors


def epic_errors(table: str) -> list[str]:
    errors = []
    seen: set[str] = set()
    for row in table.splitlines()[2:]:
        cells = [cell.strip() for cell in row.strip("|").split("|")]
        if len(cells) != 3:
            errors.append("Malformed release epic row")
            continue
        epic, disposition, evidence = cells
        if epic in seen:
            errors.append(f"{epic}: duplicate epic")
        seen.add(epic)
        errors.extend(epic_mapping_errors(epic, disposition, evidence))
    errors.extend(
        f"{epic}: missing epic" for epic in sorted(EPIC_JOURNEYS.keys() - seen)
    )
    errors.extend(
        f"{epic}: unexpected epic"
        for epic in sorted(seen - EPIC_JOURNEYS.keys())
    )
    return errors


class ReleaseJourneys(unittest.TestCase):
    def setUp(self) -> None:
        document = DOC.read_text(encoding="utf-8")
        self.table = document.split("## Release journey test map\n\n", 1)[
            1
        ].split("\n\n", 1)[0]
        self.epics = document.split("## Release epic coverage\n\n", 1)[
            1
        ].split("\n\n", 1)[0]
        self.advisory = (
            document.split("## Advisory native parity inventory\n\n", 1)[1]
            .split("\n\n## Release epic coverage", 1)[0]
            .split("\n\n")[-1]
        )

    def test_release_journeys_reference_native_tests(self) -> None:
        self.assertGreater(len(self.table.splitlines()), 2)
        self.assertEqual(mapping_errors(self.table), [])
        self.assertEqual(epic_errors(self.epics), [])

    def test_inventory_contains_the_promoted_native_evidence(self) -> None:
        self.assertEqual(promoted_mapping_errors(self.advisory), [])

    def test_promoted_evidence_cannot_be_removed_or_excluded(self) -> None:
        rows = self.advisory.splitlines()
        for scenario in (*PROMOTED_DESKTOP, *PROMOTED_IOS):
            with self.subTest(scenario=scenario):
                self.assertIn(
                    f"{scenario}: expected one promoted",
                    "\n".join(
                        promoted_mapping_errors(
                            "\n".join(
                                row
                                for row in rows
                                if not row.startswith(f"| {scenario} |")
                            )
                        )
                    ),
                )
        for before, after in (
            ("`corrupt-pointer-pick`, `pick-restart`", "Missing"),
            (
                "`corrupt-pointer-pick`, `pick-restart`",
                "Excluded. No Desktop test.",
            ),
            ("`corrupt-pointer-pick`, `pick-restart`", "`pick-restart`"),
            (
                "`ChatsUITests.testSavedStickerFileImportSurvivesRelaunch`",
                "`AppUITests.testMissing`",
            ),
        ):
            with self.subTest(after=after):
                self.assertIn(before, self.advisory)
                self.assertTrue(
                    promoted_mapping_errors(
                        self.advisory.replace(before, after)
                    )
                )

    def test_advisory_inventory_accepts_missing_work(self) -> None:
        self.assertEqual(advisory_mapping_errors(self.advisory), [])
        row = (
            "| Scenario | Android | iOS | Desktop |\n"
            "| --- | --- | --- | --- |\n"
            "| Future | Missing | Excluded. Mobile only. | Missing |"
        )
        self.assertEqual(advisory_mapping_errors(row), [])

    def test_advisory_inventory_rejects_an_unknown_present_test(self) -> None:
        row = (
            "| Scenario | Android | iOS | Desktop |\n"
            "| --- | --- | --- | --- |\n"
            "| Broken | `AppUITests.testMissing` | Missing | `missing-step` |"
        )
        errors = "\n".join(advisory_mapping_errors(row))
        self.assertIn("unknown native test AppUITests.testMissing", errors)
        self.assertIn("unknown desktop step missing-step", errors)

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

    def test_missing_or_orphan_epic_fails(self) -> None:
        rows = self.epics.splitlines()
        missing = "\n".join(row for row in rows if "Practices B:" not in row)
        self.assertIn("missing epic", "\n".join(epic_errors(missing)))
        orphan = rows[-1].replace(
            rows[-1].split("|")[1].strip(), "Orphan epic"
        )
        self.assertIn(
            "Orphan epic: unexpected epic",
            epic_errors(f"{self.epics}\n{orphan}"),
        )

    def test_exclusion_without_a_reason_fails(self) -> None:
        row = next(
            row for row in self.epics.splitlines() if "Practices B:" in row
        )
        cells = row.split("|")
        cells[3] = " "
        self.assertIn(
            "exclusion needs a reason",
            "\n".join(epic_errors(self.epics.replace(row, "|".join(cells)))),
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
