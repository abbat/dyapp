"""The bundled mobile OS baseline is exact and reviewed on every release."""

import json
from pathlib import Path
import tomllib
import unittest


ROOT = Path(__file__).resolve().parents[1]
BASELINE = ROOT / "clients" / "mobile-os-baseline.json"


class MobileOsBaselineTests(unittest.TestCase):
    def test_release_review_and_native_values_match(self) -> None:
        policy = json.loads(BASELINE.read_text())
        with (ROOT / "Cargo.toml").open("rb") as source:
            release = tomllib.load(source)["workspace"]["package"]["version"]
        self.assertEqual(policy["reviewed_release"], release)
        self.assertEqual(policy["android"], {"version": "12", "min_api": 31})
        self.assertEqual(policy["ios"], {"version": "15.0", "min_major": 15})

        android = (
            ROOT
            / "clients/android/app/src/main/kotlin/com/dyapp"
            / "OsBaseline.kt"
        ).read_text()
        self.assertIn("MIN_ANDROID_API = 31", android)
        ios = (ROOT / "clients/ios/DYApp/OSBaseline.swift").read_text()
        self.assertIn("minimumIOSMajorVersion = 15", ios)


if __name__ == "__main__":
    unittest.main()
