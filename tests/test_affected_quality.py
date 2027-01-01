"""Affected pre-push checks reuse existing gates and fail closed."""

import importlib.util
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import test_desktop_ui_test

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "tests" / "scripts" / "affected-quality.py"
SPEC = importlib.util.spec_from_file_location("affected_quality", SCRIPT)
assert SPEC is not None and SPEC.loader is not None
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)
FIXTURE_SCRIPTS = (
    "prototype-shots.py",
    "prototype_keyboard.py",
    "prototype_keyboard_fixtures.py",
)


class AffectedQualityTests(unittest.TestCase):
    def test_desktop_change_reuses_smoke_inventory(self) -> None:
        self.assertEqual(
            MODULE.commands_for(["clients/desktop/ui-tests/example.js"]),
            [MODULE.SMOKE_CHECK],
        )

    def test_shared_change_falls_back_to_quality_and_exit_status(self) -> None:
        self.assertIsNone(MODULE.commands_for(["rust/client/src/lib.rs"]))
        with patch.object(
            MODULE.subprocess,
            "check_output",
            return_value="rust/client/src/lib.rs\n",
        ):
            with patch.object(
                MODULE.subprocess,
                "run",
                return_value=subprocess.CompletedProcess(["make"], 17),
            ) as run:
                with patch.object(
                    sys,
                    "argv",
                    ["affected-quality", "--base", "deadbeef"],
                ):
                    self.assertEqual(MODULE.main(), 17)
        run.assert_called_once_with(
            ["make", "quality"], cwd=MODULE.ROOT, check=False
        )

    def test_unregistered_smoke_script_blocks_the_cheap_path(self) -> None:
        relative = "clients/desktop/ui-tests/zz-pre-push-unregistered.js"
        self.assertEqual(MODULE.commands_for([relative]), [MODULE.SMOKE_CHECK])
        with tempfile.TemporaryDirectory(dir=ROOT / "build") as temporary:
            root = Path(temporary)
            desktop = root / "clients/desktop"
            scripts = root / "tests/scripts"
            shutil.copytree(
                ROOT / "clients/desktop/ui-tests", desktop / "ui-tests"
            )
            scripts.mkdir(parents=True)
            for name in FIXTURE_SCRIPTS:
                shutil.copy2(ROOT / "tests/scripts" / name, scripts / name)
            (desktop / "ui-tests/zz-pre-push-unregistered.js").write_text(
                "// unregistered counterexample\n", encoding="utf-8"
            )
            suite = unittest.TestSuite()
            suite.addTest(
                test_desktop_ui_test.SmokeInventoryTest(
                    "test_all_smoke_scripts_are_registered_and_includes_exist"
                )
            )
            with patch.object(test_desktop_ui_test, "UI", desktop):
                result = unittest.TestResult()
                suite.run(result)
        self.assertFalse(result.wasSuccessful())

    def test_dispatcher_change_uses_its_own_regression(self) -> None:
        self.assertEqual(
            MODULE.commands_for([".beads/hooks/pre-push"]),
            [MODULE.DISPATCHER_CHECK],
        )

    def test_docs_need_quality_and_empty_changes_are_free(self) -> None:
        self.assertIsNone(MODULE.commands_for(["docs/testing/README.md"]))
        self.assertEqual(MODULE.commands_for([]), [])


if __name__ == "__main__":
    unittest.main()
