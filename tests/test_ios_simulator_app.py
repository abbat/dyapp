"""Simulator app selection keeps Debug and Release products unambiguous."""

import os
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import apple_simulator_bundle as SIMULATOR


ROOT = Path(__file__).resolve().parents[1]


class IosSimulatorAppTests(unittest.TestCase):
    def test_configuration_is_exact_and_missing_app_lists_candidates(
        self,
    ) -> None:
        with TemporaryDirectory(dir=ROOT / "build") as directory:
            products = Path(directory)
            debug = products / "Debug-iphonesimulator" / "DYApp.app"
            release = products / "Release-iphonesimulator" / "DYApp.app"
            debug.mkdir(parents=True)
            release.mkdir(parents=True)

            self.assertEqual(SIMULATOR.simulator_app(products), debug)
            with patch.dict(
                os.environ,
                {"DYAPP_IOS_ISOLATED_TEST": "startup-budget"},
            ):
                self.assertEqual(SIMULATOR.simulator_app(products), release)

            empty = products / "empty"
            empty.mkdir()
            with self.assertRaisesRegex(RuntimeError, "candidates"):
                SIMULATOR.simulator_app(empty)


if __name__ == "__main__":
    unittest.main()
