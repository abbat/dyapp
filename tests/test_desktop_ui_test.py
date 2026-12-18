"""Module entry and the isolated native smoke scope stay connected."""

from collections import Counter
from html.parser import HTMLParser
from pathlib import Path
import re
import subprocess
import unittest

UI = Path(__file__).resolve().parents[1] / "clients/desktop"
TOP = re.compile(
    r"^(?:const|let|class|function\*?|async function) ([\w$]+)", re.M
)


class Navigation(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.targets: set[str | None] = set()
        self.sections: set[str | None] = set()

    def handle_starttag(
        self,
        tag: "str",
        attrs: "list[tuple[str, str | None]] | dict[str, str | None]",
    ) -> None:
        attrs = dict(attrs)
        if tag == "button" and "data-area" in attrs:
            self.targets.add(attrs["data-area"])
        if tag == "section" and "id" in attrs:
            self.sections.add(attrs["id"])


def area_calls(source: "str") -> "list[str]":
    return re.findall(r"""\bopenArea\(\s*['"]([^'"]+)['"]""", source)


class NavigationTest(unittest.TestCase):
    def test_smoke_targets_are_real_sidebar_destinations(self) -> None:
        navigation = Navigation()
        navigation.feed((UI / "ui/index.html").read_text())
        self.assertTrue(navigation.targets)
        self.assertLessEqual(navigation.targets, navigation.sections)
        calls = [
            (path.name, target)
            for path in (UI / "ui-tests").glob("*.js")
            for target in area_calls(path.read_text())
        ]
        self.assertTrue(calls)
        for path, target in calls:
            with self.subTest(path=path, target=target):
                self.assertIn(target, navigation.targets)

    def test_calls_preserve_a_wrong_target_for_rejection(self) -> None:
        self.assertEqual(
            area_calls(
                "await openArea('chats'); await openArea('chats-area');"
            ),
            ["chats", "chats-area"],
        )


class ModuleScripts(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.scripts: list[dict[str, str | None]] = []

    def handle_starttag(
        self, tag: "str", attrs: "list[tuple[str, str | None]]"
    ) -> None:
        if tag == "script":
            self.scripts.append(dict(attrs))

    def external_modules(self) -> "bool":
        return bool(self.scripts) and all(
            script.get("type") == "module" and script.get("src")
            for script in self.scripts
        )


class ModuleEntryTest(unittest.TestCase):
    def test_shipped_page_loads_external_modules(self) -> None:
        page = ModuleScripts()
        page.feed((UI / "ui/index.html").read_text())
        self.assertTrue(page.external_modules())
        for script in page.scripts:
            source = script["src"]
            if source is None:
                self.fail("Module script source is missing")
            self.assertTrue((UI / "ui" / source).is_file())

    def test_classic_and_inline_scripts_are_rejected(self) -> None:
        for source in (
            '<script src="app.js"></script>',
            '<script type="module">run()</script>',
            '<script type="module" src="entry.js"></script>'
            '<script src="legacy.js"></script>',
            "",
        ):
            page = ModuleScripts()
            page.feed(source)
            self.assertFalse(page.external_modules())


class SmokeInventoryTest(unittest.TestCase):
    def test_all_smoke_scripts_are_registered_and_includes_exist(self) -> None:
        directory = UI / "ui-tests"
        includes = re.findall(
            r'include_str!\("([^"]+)"\)', (directory / "mod.rs").read_text()
        )
        self.assertTrue(includes)
        for name in includes:
            self.assertTrue((directory / name).is_file(), name)
        fixtures = "prototype_keyboard_fixtures.py"
        prototype_helpers = {
            "criteria.js": "prototype-shots.py",
            "criteria-text.js": "prototype-shots.py",
            "prototype-keyboard.js": "prototype_keyboard.py",
            "prototype-popups.js": fixtures,
            "prototype-collections.js": fixtures,
            "prototype-navigation-calibration.js": fixtures,
        }
        scripts = UI.parents[1] / "tests/scripts"
        for name, consumer in prototype_helpers.items():
            self.assertIn(name, (scripts / consumer).read_text())
        self.assertEqual(
            set(directory.glob("*.js")),
            {directory / name for name in includes if "/" not in name}
            | {directory / name for name in prototype_helpers},
        )
        self.assertFalse(list(UI.glob("ui-test*.js")))


class SmokeScopeTest(unittest.TestCase):
    def test_concatenated_helpers_have_unique_top_level_bindings(self) -> None:
        directory = UI / "ui-tests"
        includes = re.findall(
            r'include_str!\("([^"]+)"\)', (directory / "mod.rs").read_text()
        )
        names = Counter(
            name
            for path in includes
            for name in TOP.findall((directory / path).read_text())
        )
        self.assertTrue(names)
        self.assertEqual(
            sorted(name for name, count in names.items() if count > 1), []
        )


class ReportProblemTest(unittest.TestCase):
    def test_click_dispatches_fixed_command_and_reports_refusal(self) -> None:
        source = (UI / "ui/settings.js").read_text()
        start = source.index("const reportStatus = ")
        end = source.index("\ncontroller.showSettings", start)
        harness = """
import assert from 'node:assert/strict';
import vm from 'node:vm';
const source = process.argv[1];
for (const refuse of [false, true]) {
  const calls = [];
  const status = { hidden: false, textContent: '' };
  let click;
  const button = {
    addEventListener(event, callback) {
      assert.equal(event, 'click');
      click = callback;
    },
  };
  const controller = {};
  vm.runInNewContext(source, {
    controller,
    domById(id) {
      if (id === 'settings-report-status') return status;
      assert.equal(id, 'settings-report-problem');
      return button;
    },
    HTMLParagraphElement: class {},
    HTMLButtonElement: class {},
    strings: { 'settings.reportProblemFailed': 'localized error' },
    async invoke(...args) {
      calls.push(args);
      if (refuse) throw new Error('opener refused');
      return 'fixture destination';
    },
  });
  assert.equal(typeof click, 'function');
  click();
  const destination = await controller.reportProblemOpened;
  assert.equal(destination, refuse ? null : 'fixture destination');
  assert.deepEqual(calls, [['open_report_problem']]);
  assert.equal(status.hidden, !refuse);
  assert.equal(status.textContent, refuse ? 'localized error' : '');
}
"""
        result = subprocess.run(
            ["node", "--input-type=module", "-e", harness, source[start:end]],
            capture_output=True,
            text=True,
            check=False,
            timeout=10,
        )
        self.assertEqual(result.returncode, 0, result.stderr)


if __name__ == "__main__":
    unittest.main()
