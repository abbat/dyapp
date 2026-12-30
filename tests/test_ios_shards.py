"""Verify the Launch shard keeps the isolated test owners and deadline."""

import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch

from apple_simulator_bundle import (
    IOS_ACCESSIBILITY_CAPTION_TEST,
    IOS_ALTERED_LINK_TEST,
    IOS_ISOLATED_TESTS,
    record_startup_report,
    test_selection,
)
from startup_budget_tests import SOURCE, budget, report as budget_report
from test_ios_evidence import APPLE


class IosShards(unittest.TestCase):
    def test_shared_launch_shard_configures_simulator_languages(self) -> None:
        products = Mock(spec=Path)
        products.glob.return_value = [Path("DYApp.xctestrun")]
        reports = Path("reports")
        with (
            patch.dict(
                APPLE.os.environ, {"DYAPP_IOS_SHARD": "launch"}, clear=True
            ),
            patch.object(
                APPLE,
                "ios_destination",
                return_value=("simulator", "destination"),
            ),
            patch.object(APPLE, "run") as run,
            patch.object(
                APPLE, "configure_simulator_languages"
            ) as configure_languages,
        ):
            APPLE.prepare_ios(
                ["xcodebuild"], reports, products, "shared", None
            )

        run.assert_called_once_with(
            ["xcrun", "simctl", "bootstatus", "simulator", "-b"],
            reports / "simulator-boot.log",
            timeout=180,
        )
        configure_languages.assert_called_once_with("simulator", reports)

    def test_accessibility_caption_fixture_runs_only_in_settings(self) -> None:
        env = {"DYAPP_IOS_TEST_DEADLINE": "5000"}
        with patch.dict(os.environ, {**env, "DYAPP_IOS_SHARD": "main"}):
            selection, _ = test_selection("ios", None)
            self.assertIn(
                f"-skip-testing:{IOS_ACCESSIBILITY_CAPTION_TEST}", selection
            )
        with patch.dict(os.environ, {**env, "DYAPP_IOS_SHARD": "settings"}):
            selection, _ = test_selection("ios", None)
            self.assertIn(
                f"-only-testing:{IOS_ACCESSIBILITY_CAPTION_TEST}", selection
            )

    def test_project_declares_english_and_russian_regions(self) -> None:
        root = Path(__file__).resolve().parents[1]
        config = (root / "clients/ios/project.yml").read_text(encoding="utf-8")
        self.assertRegex(config, r"(?m)^knownRegions: \[en, ru\]$")

    def test_project_compiles_every_handwritten_app_source(self) -> None:
        root = Path(__file__).resolve().parents[1]
        config = (root / "clients/ios/project.yml").read_text(encoding="utf-8")
        declared = set(re.findall(r"DYApp/[A-Za-z0-9_]+\.swift", config))
        actual = {
            f"DYApp/{path.name}"
            for path in (root / "clients/ios/DYApp").glob("*.swift")
        }
        self.assertEqual(declared, actual)

    def test_launch_and_main_do_not_duplicate_the_launch_suite(self) -> None:
        launch = "DYAppUITests/LaunchTests"
        env = {"DYAPP_IOS_TEST_DEADLINE": "5000"}
        with patch.dict(os.environ, {**env, "DYAPP_IOS_SHARD": "launch"}):
            first_receive = IOS_ISOLATED_TESTS["first-run-receive"]
            self.assertEqual(
                test_selection("ios", None),
                (
                    [
                        f"-only-testing:{launch}",
                        f"-skip-testing:{first_receive}",
                        f"-skip-testing:{IOS_ALTERED_LINK_TEST}",
                    ],
                    "5000",
                ),
            )
        with patch.dict(os.environ, {**env, "DYAPP_IOS_SHARD": "main"}):
            selection, deadline = test_selection("ios", None)
            self.assertIn(f"-skip-testing:{launch}", selection)
            self.assertEqual(deadline, "4040")

    def test_startup_budget_uses_release_and_owns_its_test(self) -> None:
        self.assertEqual(APPLE.test_configuration("startup-budget"), "Release")
        self.assertEqual(
            APPLE.test_configuration("first-run-receive"), "Debug"
        )
        selection, _ = test_selection("ios", "startup-budget")
        self.assertEqual(
            selection,
            [f"-only-testing:{IOS_ISOLATED_TESTS['startup-budget']}"],
        )

    def test_startup_report_binds_release_binary_and_runtime(self) -> None:
        build = Path(__file__).resolve().parents[1] / "build"
        build.mkdir(exist_ok=True)
        with TemporaryDirectory(dir=build) as temporary:
            root = Path(temporary)
            reports = root / "reports"
            reports.mkdir()
            binary = root / "products/Release-iphonesimulator/DYApp.app/DYApp"
            binary.parent.mkdir(parents=True)
            binary.write_bytes(b"release-binary")
            samples = json.loads(budget_report(100))["samples"]
            (reports / "samples.json").write_text(json.dumps(samples))

            def output(command: list[str], text: bool) -> str:
                if command[:2] == ["git", "rev-parse"]:
                    return f"{SOURCE}\n"
                return json.dumps(
                    {"devices": {"runtime-1": [{"udid": "simulator"}]}}
                )

            with (
                patch.dict(
                    os.environ,
                    {"GITHUB_SHA": SOURCE, "RUNNER_NAME": "runner"},
                ),
                patch.object(subprocess, "check_output", output),
            ):
                record_startup_report(
                    reports,
                    root / "products",
                    "simulator",
                    "startup-budget",
                )
            data = (reports / "cold-start-ios.json").read_bytes()
            measured = budget.series(data, SOURCE)
            self.assertEqual(measured.median, 100)
            self.assertEqual(
                measured.build, hashlib.sha256(b"release-binary").hexdigest()
            )
            self.assertIn("runtime-1", measured.identity)
