"""Contract tests for the iOS screenshot export inventory."""

import importlib.util
import json
import plistlib
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory
from typing import TextIO
import unittest
from unittest.mock import Mock, patch
from uuid import NAMESPACE_OID, uuid5
import apple_simulator_bundle as SIMULATOR
import apple_test_logs as LOGS


ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "apple_test_in_ci", ROOT / "tests/scripts/apple-test-in-ci.py"
)
assert SPEC is not None and SPEC.loader is not None, (
    "Python source loader unavailable"
)
APPLE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(APPLE)


class IosEvidence(unittest.TestCase):
    def test_one_exported_image_cannot_satisfy_two_states(self) -> None:
        states = ("sticker-pack-saved-en", "sticker-pack-picker-en")
        manifest = [
            {
                "attachments": [
                    {
                        "suggestedHumanReadableName": f"{state}.png",
                        "exportedFileName": "same-frame.png",
                    }
                    for state in states
                ]
            }
        ]
        with self.assertRaisesRegex(RuntimeError, "shared between entries"):
            APPLE.evidence_file(
                Path("attachments"), manifest, "sticker-pack-saved-en", ".png"
            )

    def test_built_sticker_fixture_requires_boolean_file_sharing(self) -> None:
        with TemporaryDirectory() as directory:
            products = Path(directory)
            app = products / "Debug-iphonesimulator" / "DYApp.app"
            app.mkdir(parents=True)
            plist = app / "Info.plist"
            metadata = {
                "UIFileSharingEnabled": True,
                "LSSupportsOpeningDocumentsInPlace": True,
            }
            plist.write_bytes(plistlib.dumps(metadata))
            APPLE.verify_sticker_fixture_bundle(products)
            for key in metadata:
                with self.subTest(key=key):
                    plist.write_bytes(plistlib.dumps({**metadata, key: "YES"}))
                    with self.assertRaisesRegex(RuntimeError, key):
                        APPLE.verify_sticker_fixture_bundle(products)

    def test_warm_install_reboots_once_only_on_timeout(self) -> None:
        timeout = RuntimeError("installation timed out")
        timeout.__cause__ = subprocess.TimeoutExpired("simctl", 180)
        rejected = RuntimeError("invalid bundle")
        with TemporaryDirectory() as directory:
            products = Path(directory)
            (products / "Debug-iphonesimulator" / "DYApp.app").mkdir(
                parents=True
            )
            for name, failures, attempts, reboots in (
                ("recovered", [timeout, None], 2, 1),
                ("timed-out-again", [timeout, timeout], 2, 1),
                ("invalid-bundle", [rejected], 1, 0),
            ):
                with (
                    self.subTest(name=name),
                    patch.object(
                        SIMULATOR, "run", side_effect=failures
                    ) as install,
                    patch.object(SIMULATOR, "reboot_simulator") as reboot,
                ):
                    reports = products / name
                    reports.mkdir()
                    if failures[-1] is None:
                        SIMULATOR.install_simulator_app(
                            products, reports, "fixture"
                        )
                    else:
                        with self.assertRaises(RuntimeError) as failure:
                            SIMULATOR.install_simulator_app(
                                products, reports, "fixture"
                            )
                        self.assertIs(failure.exception, failures[-1])
                    self.assertEqual(install.call_count, attempts)
                    self.assertEqual(reboot.call_count, reboots)
                    if reboots:
                        reboot.assert_called_once_with(
                            "fixture", reports / "warm-install-recovery"
                        )

    def test_localized_geometry_requires_the_expected_locale(self) -> None:
        receipt = (
            b"element=(0, 0, 20, 20) viewport=(0, 0, 30, 30) "
            b"locale=en_US actualTextSize=accessibility-medium"
        )
        self.assertTrue(APPLE.localized_geometry(receipt, "en_US"))
        self.assertFalse(APPLE.localized_geometry(receipt, "ru_RU"))
        self.assertFalse(
            APPLE.localized_geometry(receipt.split(b" ", 1)[0], "en_US")
        )

    def test_localized_geometry_requires_a_visible_rectangle(self) -> None:
        for element in (
            "(10.25, 16, 5, 6)",
            "(12, 16, 21, 6)",
            "(12, 16, 0, 6)",
            "(12, NaN, 5, 6)",
            "(12, 16, 5)",
            "unmeasured",
        ):
            with self.subTest(element=element):
                receipt = (
                    f"element={element} viewport=(11, 15, 20, 20) "
                    "locale=en_US actualTextSize=accessibility-medium"
                ).encode()
                self.assertFalse(APPLE.localized_geometry(receipt, "en_US"))
        visible = (
            b"element=(11.5, 16, 19.5, 19) viewport=(11, 15, 20, 20) "
            b"locale=en_US actualTextSize=accessibility-medium"
        )
        self.assertTrue(APPLE.localized_geometry(visible, "en_US"))

    def test_media_cache_export_requires_geometry_for_every_state(
        self,
    ) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with TemporaryDirectory(dir=build) as temporary:
            reports = Path(temporary)
            prefixes = (
                "media-cache-settings",
                "media-cache-confirmation",
                "photo-download-policy",
                "photo-download-always",
                "photo-download-on-tap",
                "settings-privacy",
                "presence-matches",
                "presence-nobody",
                "presence-hint",
                "settings-notifications",
                "settings-notifications-blocked",
            )
            for language, locale in (("en", "en_US"), ("ru", "ru_RU")):
                directory = reports / f"media-cache-{language}"
                directory.mkdir()
                entries = []
                receipt = (
                    "element=(0, 0, 20, 20) viewport=(0, 0, 30, 30) "
                    f"locale={locale} actualTextSize=accessibility-medium"
                ).encode()
                for prefix in prefixes:
                    stem = f"{prefix}-{language}"
                    for label, content in (
                        (f"{stem}.png", b"\x89PNG\r\n\x1a\n"),
                        (f"{stem}-geometry.txt", receipt),
                    ):
                        (directory / label).write_bytes(content)
                        entries.append(
                            {
                                "exportedFileName": label,
                                "suggestedHumanReadableName": label,
                            }
                        )
                (directory / "manifest.json").write_text(
                    json.dumps([{"attachments": entries}])
                )
            bundle = reports / "test.xcresult"
            with patch.object(APPLE, "run") as export:
                digests = APPLE.export_media_cache_evidence(
                    reports, reports, bundle
                )
                self.assertEqual(len(digests), 4 * len(prefixes))
                geometry = (
                    reports
                    / "media-cache-en/media-cache-confirmation-en-geometry.txt"
                )
                geometry.write_bytes(
                    geometry.read_bytes().replace(b"en_US", b"ru_RU")
                )
                export.reset_mock()
                with self.assertRaisesRegex(
                    RuntimeError, "media-cache-confirmation-en"
                ):
                    APPLE.export_media_cache_evidence(reports, reports, bundle)
                self.assertEqual(export.call_count, 2)
                self.assertIn(
                    "ChatsUITests/testMediaCacheBudgetAndClearInRussian()",
                    export.call_args.args[0],
                )

    def test_failed_english_extraction_still_attempts_russian(self) -> None:
        reports = ROOT / "build"
        bundle = reports / "test.xcresult"
        with (
            patch.object(
                APPLE,
                "run",
                side_effect=[RuntimeError("English export"), None],
            ) as export,
            self.assertRaisesRegex(RuntimeError, "English export"),
        ):
            APPLE.export_media_cache_evidence(reports, reports, bundle)
        self.assertEqual(export.call_count, 2)
        self.assertEqual(
            export.call_args.args[0][-1],
            "ChatsUITests/testMediaCacheBudgetAndClearInRussian()",
        )

    def test_identity_export_requires_localized_evidence(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with TemporaryDirectory(dir=build) as temporary:
            reports = Path(temporary)
            directory = reports / "identity-persistence-en"
            directory.mkdir()
            entries = []
            missing = "identity-recovery"
            for state in SIMULATOR.IDENTITY_CAPTURE_STATES:
                if state == missing:
                    continue
                stem = f"{state}-en"
                for kind, suffix, content in (
                    ("", "png", b"\x89PNG\r\n\x1a\n"),
                    (
                        "-geometry",
                        "txt",
                        b"element=(0, 0, 20, 20) viewport=(0, 0, 30, 30) "
                        b"locale=en_US actualTextSize=accessibility-medium",
                    ),
                ):
                    name = f"{stem}{kind}.{suffix}"
                    readable_name = f"{stem}{kind}_0_1.{suffix}"
                    (directory / name).write_bytes(content)
                    entries.append(
                        {
                            "exportedFileName": name,
                            "suggestedHumanReadableName": readable_name,
                        }
                    )
            (directory / "manifest.json").write_text(
                json.dumps([{"attachments": entries}])
            )
            with (
                patch.object(LOGS, "run") as export,
                self.assertRaisesRegex(RuntimeError, "identity-recovery-en"),
            ):
                APPLE.export_persistence_evidence(
                    reports, reports / "test.xcresult"
                )
            self.assertEqual(export.call_count, 2)

            (directory / "network-setup-en-geometry.txt").write_text(
                "element=(0, 0, 20, 20) viewport=(0, 0, 30, 30) locale=ru_RU "
                "actualTextSize=accessibility-medium"
            )
            with (
                patch.object(LOGS, "run"),
                self.assertRaisesRegex(
                    RuntimeError, "Invalid geometry receipt: network-setup-en"
                ),
            ):
                APPLE.export_persistence_evidence(
                    reports, reports / "test.xcresult"
                )

    def test_received_view_export_requires_opened_profile(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with TemporaryDirectory(dir=build) as temporary:
            reports = Path(temporary)
            directory = reports / "incoming-profile-view-ru"
            directory.mkdir()
            stem = "incoming-profile-view-ru-history"
            (directory / "history.png").write_bytes(b"\x89PNG\r\n\x1a\n")
            (directory / "history.txt").write_text(
                "element=(1.0, 1.0, 20.0, 20.0) "
                "viewport=(0.0, 0.0, 30.0, 30.0) locale=ru_RU "
                "actualTextSize=accessibility-medium"
            )
            entries = [
                {
                    "exportedFileName": f"history.{suffix}",
                    "suggestedHumanReadableName": f"{stem}{kind}_0_1.{suffix}",
                }
                for kind, suffix in (("", "png"), ("-geometry", "txt"))
            ]
            (directory / "manifest.json").write_text(
                json.dumps([{"attachments": entries}])
            )
            with (
                patch.object(APPLE, "run"),
                self.assertRaisesRegex(
                    RuntimeError, "incoming-profile-view-ru-profile"
                ),
            ):
                APPLE.export_received_view_evidence(
                    reports, reports / "test.xcresult", "ru"
                )

    def test_sticker_export_requires_all_states_in_both_languages(
        self,
    ) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with TemporaryDirectory(dir=build) as temporary:
            reports = Path(temporary)

            def export(arguments: list[str], _log: Path) -> None:
                directory = Path(
                    arguments[arguments.index("--output-path") + 1]
                )
                directory.mkdir(parents=True)
                language = directory.name.rsplit("-", 1)[1]
                locale = {"en": "en_US", "ru": "ru_RU"}[language]
                entries = []
                for state in (
                    "sticker-media-expired",
                    "sticker-pack-waiting",
                    "sticker-pack-saved",
                    "sticker-pack-picker",
                    "sticker-pack-manager",
                    "chat-composer-draft",
                    "chat-incoming-request",
                    "chat-reply-edited",
                    "chat-reply-deleted",
                ):
                    if scenario == f"{state}-{language}":
                        continue
                    name = f"{state}.png"
                    (directory / name).write_bytes(b"\x89PNG\r\n\x1a\n")
                    exported = f"{state}-{language}_0_1.png"
                    entries.append(
                        {
                            "exportedFileName": name,
                            "suggestedHumanReadableName": exported,
                        }
                    )
                    geometry = f"{state}.txt"
                    size = (
                        "requestedTextSize"
                        if scenario == "unmeasured"
                        else "actualTextSize"
                    )
                    details = (
                        "input=(0, 0, 10, 20) send=(10, 0, 10, 20) "
                        "keyboard=(0, 55, 55, 30) "
                        if state == "chat-composer-draft"
                        else ""
                    )
                    (directory / geometry).write_text(
                        "element=(0, 0, 20, 20) viewport=(0, 0, 55, 55) "
                        f"{details}locale={locale} {size}=accessibility-medium"
                    )
                    stem = f"{state}-{language}-geometry"
                    entries.append(
                        {
                            "exportedFileName": geometry,
                            "suggestedHumanReadableName": f"{stem}_0_1.txt",
                        }
                    )
                (directory / "manifest.json").write_text(
                    json.dumps([{"attachments": entries}])
                )

            with patch.object(LOGS, "run", side_effect=export):
                scenario = "chat-reply-deleted-ru"
                with self.assertRaisesRegex(RuntimeError, scenario):
                    APPLE.export_sticker_evidence(
                        reports / scenario, reports / "test.xcresult"
                    )
                scenario = "unmeasured"
                with self.assertRaisesRegex(
                    RuntimeError, "Invalid geometry receipt"
                ):
                    APPLE.export_sticker_evidence(
                        reports / scenario, reports / "test.xcresult"
                    )
                scenario = "complete"
                self.assertEqual(
                    len(
                        APPLE.export_sticker_evidence(
                            reports / scenario, reports / "test.xcresult"
                        )
                    ),
                    36,
                )

    def test_shards_preserve_the_isolated_chat_case(self) -> None:
        chats = "DYAppUITests/ChatsUITests"
        incoming = SIMULATOR.IOS_ISOLATED_TESTS["incoming-profile-view"]
        altered = (
            "DYAppUITests/LaunchTests/"
            "testLinkOwnerRejectsAlteredInvitationBeforeConfirmation"
        )
        with patch.dict(APPLE.os.environ, {"DYAPP_IOS_TEST_DEADLINE": "5000"}):
            with patch.dict(APPLE.os.environ, {"DYAPP_IOS_SHARD": "main"}):
                selection, _ = APPLE.test_selection("ios", None)
                self.assertIn(f"-skip-testing:{chats}", selection)
                self.assertIn(f"-skip-testing:{altered}", selection)
                for suite in ("ProfileUITests", "SearchUITests"):
                    self.assertIn(
                        f"-skip-testing:DYAppUITests/{suite}", selection
                    )
            with patch.dict(APPLE.os.environ, {"DYAPP_IOS_SHARD": "search"}):
                selection, deadline = APPLE.test_selection("ios", None)
                self.assertEqual(
                    selection, ["-only-testing:DYAppUITests/SearchUITests"]
                )
                self.assertEqual(deadline, "5000")
            with patch.dict(APPLE.os.environ, {"DYAPP_IOS_SHARD": "profile"}):
                selection, _ = APPLE.test_selection("ios", None)
                self.assertEqual(
                    selection, ["-only-testing:DYAppUITests/ProfileUITests"]
                )
            with patch.dict(
                APPLE.os.environ, {"DYAPP_IOS_SHARD": "conversations"}
            ):
                selection, _ = APPLE.test_selection("ios", None)
                self.assertEqual(
                    selection,
                    [
                        *(
                            f"-only-testing:{chats}/{name}"
                            for name in SIMULATOR.IOS_CONVERSATION_TESTS
                        ),
                        f"-only-testing:{altered}",
                    ],
                )
                groups = SIMULATOR.CONVERSATION_CAPTURE_GROUPS
                for carriers, _ in groups.values():
                    for carrier in carriers:
                        selected = f"-only-testing:DYAppUITests/{carrier[:-2]}"
                        self.assertIn(selected, selection)
            settings = [
                f"{chats}/testMediaCacheBudgetAndClearIn{language}"
                for language in ("English", "Russian")
            ]
            persistence = f"{chats}/testPhotoDownloadPolicySurvivesRelaunch"
            with patch.dict(APPLE.os.environ, {"DYAPP_IOS_SHARD": "settings"}):
                selection, _ = APPLE.test_selection("ios", None)
                self.assertEqual(
                    selection,
                    [
                        *(f"-only-testing:{name}" for name in settings),
                        f"-only-testing:{persistence}",
                        "-only-testing:"
                        f"{SIMULATOR.IOS_ACCESSIBILITY_CAPTION_TEST}",
                    ],
                )
            with patch.dict(APPLE.os.environ, {"DYAPP_IOS_SHARD": "chats"}):
                selection, _ = APPLE.test_selection("ios", None)
                self.assertEqual(
                    selection,
                    [
                        f"-only-testing:{chats}",
                        f"-skip-testing:{incoming}",
                        *(
                            f"-skip-testing:{name}"
                            for name in (*settings, persistence)
                        ),
                        *(
                            f"-skip-testing:{chats}/{name}"
                            for name in SIMULATOR.IOS_CONVERSATION_TESTS
                        ),
                    ],
                )
            selection, _ = APPLE.test_selection("ios", "incoming-profile-view")
            self.assertEqual(selection, [f"-only-testing:{incoming}"])

    def test_unit_shard_owns_the_unit_target(self) -> None:
        env = {"DYAPP_IOS_TEST_DEADLINE": "5000"}
        with patch.dict(APPLE.os.environ, {**env, "DYAPP_IOS_SHARD": "unit"}):
            self.assertEqual(
                APPLE.test_selection("ios", None),
                (["-only-testing:DYAppTests"], "5000"),
            )
        with patch.dict(APPLE.os.environ, {**env, "DYAPP_IOS_SHARD": "main"}):
            selection, _ = APPLE.test_selection("ios", None)
            self.assertIn("-skip-testing:DYAppTests", selection)

    def test_launch_assertion_recovery_reboots_and_preserves_first_run(
        self,
    ) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with TemporaryDirectory(dir=build) as temporary:
            reports = Path(temporary)
            result = reports / "ios.xcresult"
            result.mkdir()
            (reports / "tests.log").write_text(
                "<unknown>:0: error: -[Test test] : "
                "Failed to get background assertion for target app "
                "with pid 1: "
                "Timed out while acquiring background assertion.\n"
            )
            with (
                patch.object(LOGS, "keep_launch_failure_log"),
                patch.object(
                    LOGS,
                    "run",
                    side_effect=[RuntimeError("launch"), None, None, None],
                ) as invoke,
            ):
                APPLE.run_apple_tests(
                    ["xcodebuild", "test"], reports, result, "SIM", None, True
                )
            self.assertEqual(invoke.call_count, 4)
            self.assertEqual(
                invoke.call_args_list[1].args[0],
                ["xcrun", "simctl", "shutdown", "SIM"],
            )
            self.assertEqual(
                invoke.call_args_list[2].args[0],
                ["xcrun", "simctl", "bootstatus", "SIM", "-b"],
            )
            first = reports / "launch-recovery"
            self.assertTrue((first / "tests.log").is_file())
            self.assertTrue((first / "ios.xcresult").is_dir())

    def test_runner_boot_recovery_requires_no_test_execution(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with TemporaryDirectory(dir=build) as temporary:
            log = Path(temporary) / "tests.log"
            runner_exit = (
                "DYAppUITests-Runner (4868) encountered an error "
                "(Early unexpected exit, operation never finished "
                "bootstrapping - no restart will be attempted. "
                "(Underlying Error: Test crashed with signal kill "
                "before starting test execution.))\n"
            )
            log.write_text(runner_exit)
            self.assertTrue(LOGS.only_launch_failures(log))
            started = "Test Case '-[LaunchTests testSettings]' started.\n"
            log.write_text(started + runner_exit)
            self.assertFalse(LOGS.only_launch_failures(log))

    def test_launch_assertion_recovery_rejects_a_real_test_failure(
        self,
    ) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with TemporaryDirectory(dir=build) as temporary:
            reports = Path(temporary)
            (reports / "tests.log").write_text(
                "<unknown>:0: error: -[Test testLaunch] : "
                "Failed to get background assertion for target app "
                "with pid 1: "
                "Timed out while acquiring background assertion.\n"
                "/tmp/ChatsUITests.swift:1: error: "
                "-[Test test] : XCTAssertTrue failed\n"
            )
            with (
                patch.object(
                    LOGS, "run", side_effect=RuntimeError("tests")
                ) as invoke,
                self.assertRaisesRegex(RuntimeError, "tests"),
            ):
                APPLE.run_apple_tests(
                    ["xcodebuild", "test"],
                    reports,
                    reports / "ios.xcresult",
                    "SIM",
                    None,
                    True,
                )
            invoke.assert_called_once()
            self.assertTrue((reports / "tests.log").is_file())

    def test_launch_assertion_recovery_does_not_repeat_its_retry(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with TemporaryDirectory(dir=build) as temporary:
            reports = Path(temporary)
            (reports / "tests.log").write_text(
                "<unknown>:0: error: -[Test test] : "
                "Failed to get background assertion for target app "
                "with pid 1: "
                "Timed out while acquiring background assertion.\n"
            )
            with (
                patch.object(LOGS, "keep_launch_failure_log"),
                patch.object(
                    LOGS,
                    "run",
                    side_effect=[
                        RuntimeError("first"),
                        None,
                        None,
                        RuntimeError("retry"),
                    ],
                ) as invoke,
                self.assertRaisesRegex(RuntimeError, "retry"),
            ):
                APPLE.run_apple_tests(
                    ["xcodebuild", "test"],
                    reports,
                    reports / "ios.xcresult",
                    "SIM",
                    None,
                    True,
                )
            self.assertEqual(invoke.call_count, 4)

    def test_export_failure_preserves_the_original_test_failure(self) -> None:
        reports = ROOT / "build"
        bundle = ROOT / "tests"
        failure = RuntimeError("test inventory failed")
        with (
            patch.dict(APPLE.os.environ, {"DYAPP_IOS_UI_FIXTURES": "1"}),
            patch.object(APPLE, "verify_results", side_effect=failure),
            patch.object(Path, "mkdir"),
            patch.object(
                APPLE, "export_search_hide_evidence", side_effect=OSError
            ) as export,
            patch.object(APPLE, "export_profile_evidence") as export_profile,
            patch.object(APPLE.sys, "stderr"),
            self.assertRaises(RuntimeError) as caught,
        ):
            APPLE.verify_results_with_evidence(reports, bundle, False, "ios")
        self.assertIs(caught.exception, failure)
        export.assert_called_once_with(reports / "attachments", bundle)
        export_profile.assert_called_once_with(reports / "attachments", bundle)

    def test_failed_settings_inventory_still_exports_captures(self) -> None:
        reports = ROOT / "build"
        bundle = ROOT / "tests"
        failure = subprocess.CalledProcessError(1, ["check-apple-results"])
        env = {"DYAPP_IOS_SHARD": "settings", "DYAPP_IOS_UI_FIXTURES": "1"}
        with (
            patch.dict(APPLE.os.environ, env),
            patch.object(APPLE, "verify_results", side_effect=failure),
            patch.object(Path, "mkdir"),
            patch.object(APPLE, "export_media_cache_evidence") as export,
            self.assertRaises(subprocess.CalledProcessError) as caught,
        ):
            APPLE.verify_results_with_evidence(reports, bundle, False, "ios")
        self.assertIs(caught.exception, failure)
        export.assert_called_once_with(
            reports / "attachments", reports, bundle
        )

    def test_failed_chats_inventory_retains_independent_captures(self) -> None:
        reports = ROOT / "build"
        bundle = ROOT / "tests"
        attachments = reports / "attachments"
        failure = RuntimeError("test inventory failed")
        env = {"DYAPP_IOS_SHARD": "chats", "DYAPP_IOS_UI_FIXTURES": "1"}
        with (
            patch.dict(APPLE.os.environ, env),
            patch.object(APPLE, "verify_results", side_effect=failure),
            patch.object(Path, "mkdir"),
            patch.object(
                APPLE, "export_chat_evidence", side_effect=ValueError
            ) as export_profile,
            patch.object(APPLE, "export_sticker_evidence") as export_stickers,
            patch.object(APPLE, "export_chat_group") as export_group,
            patch.object(
                APPLE, "export_received_view_evidence"
            ) as export_views,
            patch.object(APPLE.sys, "stderr"),
            self.assertRaises(RuntimeError) as caught,
        ):
            APPLE.verify_results_with_evidence(reports, bundle, False, "ios")
        self.assertIs(caught.exception, failure)
        export_profile.assert_called_once_with(attachments, reports, bundle)
        export_stickers.assert_called_once_with(attachments, bundle)
        for group in ("contact-verification", "client-diagnostics"):
            export_group.assert_any_call(attachments, bundle, group)
        export_group.assert_any_call(attachments, bundle, "contact-new-device")
        export_views.assert_called_once_with(attachments, bundle, "ru")

    def test_failed_main_retains_all_evidence_groups(self) -> None:
        env = {"DYAPP_IOS_SHARD": "main", "DYAPP_IOS_UI_FIXTURES": "1"}
        self.enterContext(patch.dict(APPLE.os.environ, env))
        self.enterContext(patch.object(Path, "mkdir"))
        diagnostic = patch.object(APPLE, "retain_ios_diagnostic")
        retain = self.enterContext(diagnostic)
        APPLE.export_partial_ios_evidence(ROOT, ROOT, False, "ios")
        exports = tuple(call.args[0] for call in retain.call_args_list)
        persistence, devices, lock = exports
        self.assertIs(persistence, APPLE.export_persistence_evidence)
        self.assertIs(devices, APPLE.export_linked_devices_evidence)
        self.assertIs(lock, APPLE.export_main_search_evidence)

    def test_xctest_budget_accounts_for_job_preparation(self) -> None:
        self.assertEqual(LOGS.xctest_timeout(None, 100), 3600)
        self.assertEqual(LOGS.xctest_timeout("6500", 100), 3600)
        self.assertEqual(LOGS.xctest_timeout("5000", 1500), 3500)
        with self.assertRaisesRegex(
            RuntimeError, "exhausted the XCTest budget"
        ):
            LOGS.xctest_timeout("5000", 5000)

    def test_failure_summary_timeout_returns_a_diagnostic(self) -> None:
        reports = ROOT / "build"
        bundle = ROOT / "tests"
        with (
            patch.object(
                APPLE.subprocess,
                "run",
                side_effect=APPLE.subprocess.TimeoutExpired(
                    "xcresulttool", 30
                ),
            ) as command,
            patch.object(LOGS, "record_test_inventory") as inventory,
        ):
            summary = LOGS.failed_test_summary(bundle, reports)
        self.assertEqual(command.call_args.kwargs["timeout"], 30)
        self.assertEqual(summary, ["XCTest failure summary timed out"])
        inventory.assert_called_once_with(reports, bundle)

    def test_timeout_reports_only_the_captured_tail(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with TemporaryDirectory(dir=build) as temporary:
            log = Path(temporary) / "tests.log"

            def timeout(
                arguments: list[str], *, stdout: TextIO, **_options: object
            ) -> None:
                stdout.write(f"Earlier output\n{'x' * 4096}\nLast test\n")
                raise APPLE.subprocess.TimeoutExpired(arguments, 1)

            with (
                patch.object(APPLE.subprocess, "run", side_effect=timeout),
                self.assertRaisesRegex(
                    RuntimeError, "Command timed out"
                ) as caught,
            ):
                APPLE.run(["xcodebuild"], log, timeout=1)
            self.assertIn("Last test", str(caught.exception))
            self.assertNotIn("Earlier output", str(caught.exception))
            self.assertTrue(log.read_text().startswith("Earlier output"))

    def test_search_shard_exports_only_its_required_states(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with (
            TemporaryDirectory(dir=build) as temporary,
            patch.dict(
                APPLE.os.environ,
                {"DYAPP_IOS_SHARD": "search", "DYAPP_IOS_UI_FIXTURES": "1"},
            ),
            patch.object(
                APPLE,
                "export_localized_evidence",
                return_value={"search": "digest"},
            ) as export,
            patch.object(APPLE, "record_simulator_provenance") as provenance,
        ):
            reports = Path(temporary)
            bundle = reports / "test.xcresult"
            app = reports / "Debug-iphonesimulator" / "DYApp.app"
            app.mkdir(parents=True)
            APPLE.record_products(
                reports, reports, bundle, "simulator", None, "ios"
            )
            export.assert_called_once_with(
                reports / "attachments",
                bundle,
                "search",
                (
                    "SearchUITests/testSearchScreensInEnglish()",
                    "SearchUITests/testSearchScreensInRussian()",
                ),
                ("search-form", "search-results", "search-filters"),
            )
            provenance.assert_called_once_with(
                reports / "attachments",
                [app],
                "simulator",
                {"search": "digest"},
            )

    def test_composer_geometry_rejects_occlusion_and_outside_controls(
        self,
    ) -> None:
        receipt = (
            b"element=(0, 0, 20, 20) viewport=(0, 0, 55, 55) "
            b"input=(0, 0, 10, 20) send=(10, 0, 10, 20) "
            b"keyboard=(0, 55, 55, 30) locale=en_US "
            b"actualTextSize=accessibility-medium"
        )
        self.assertTrue(
            SIMULATOR.localized_geometry(receipt, "en_US", composer=True)
        )
        for before, after in (
            (b"send=(10,", b"send=(15,"),
            (b"keyboard=(0, 55,", b"keyboard=(0, 15,"),
        ):
            self.assertFalse(
                SIMULATOR.localized_geometry(
                    receipt.replace(before, after), "en_US", composer=True
                )
            )

    def test_profile_export_requires_each_publication_screen(self) -> None:
        reports = ROOT / "build"
        bundle = reports / "test.xcresult"
        with patch.object(APPLE, "export_localized_evidence") as export:
            APPLE.export_profile_evidence(reports, bundle)
        export.assert_called_once_with(
            reports,
            bundle,
            "profile",
            (
                "ProfileUITests/testPublishedProfileEvidenceInEnglish()",
                "ProfileUITests/testPublishedProfileEvidenceInRussian()",
            ),
            (
                "profile-editor",
                "profile-preview",
                "profile-published",
                "profile-photos",
                "profile-withdrawal-refused",
            ),
        )

    def test_export_rejects_a_different_checkout(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with TemporaryDirectory(dir=build) as temporary:
            reports = Path(temporary)
            app = reports / "Debug-iphonesimulator" / "DYApp.app"
            app.mkdir(parents=True)
            (app / "DYApp").write_bytes(b"test executable")
            attachments = reports / "attachments"
            attachments.mkdir()
            with (
                patch.object(APPLE, "run"),
                patch.object(APPLE, "validate_ios_attachments"),
                patch.multiple(
                    APPLE,
                    export_received_view_evidence=Mock(return_value={}),
                    export_sticker_evidence=Mock(return_value={}),
                    export_chat_group=Mock(return_value={}),
                    export_media_cache_evidence=Mock(return_value={}),
                ),
                patch.object(
                    APPLE.subprocess, "check_output", return_value="checkout\n"
                ),
                patch.dict(APPLE.os.environ, {"GITHUB_SHA": "workflow"}),
                self.assertRaisesRegex(
                    RuntimeError, "differs from the CI source"
                ),
            ):
                APPLE.export_ios_evidence(
                    reports, reports / "test.xcresult", [app], "simulator"
                )
            self.assertFalse((attachments / "provenance.json").exists())

    def test_unrelated_png_cannot_replace_the_missing_state(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with TemporaryDirectory(dir=build) as temporary:
            directory = Path(temporary)
            attachments = []
            states = ("empty", "eligible-target", "sent")
            for index, state in enumerate(states):
                stem = f"ios-profile-share-en-{state}"
                for name, suffix, content in (
                    (stem, ".png", b"\x89PNG\r\n\x1a\n"),
                    (
                        f"{stem}-geometry",
                        ".txt",
                        b"element=(0, 0, 20, 20) viewport=(0, 0, 30, 30) "
                        b"locale=en_US actualTextSize=accessibility-medium",
                    ),
                ):
                    exported = f"{index}{suffix}"
                    token = "1"
                    if index == 0:
                        token = str(uuid5(NAMESPACE_OID, name)).upper()
                    readable_name = f"{name}_0_{token}{suffix}"
                    (directory / exported).write_bytes(content)
                    attachments.append(
                        {
                            "exportedFileName": exported,
                            "suggestedHumanReadableName": readable_name,
                        }
                    )
            manifest = directory / "manifest.json"
            manifest.write_text(json.dumps([{"attachments": attachments}]))
            digests = APPLE.validate_ios_attachments(directory, "en")
            self.assertEqual(
                set(digests),
                {"0.png", "0.txt", "1.png", "1.txt", "2.png", "2.txt"},
            )
            geometry = directory / "0.txt"
            receipt = geometry.read_bytes()
            for invalid in (
                receipt.replace(b"actualTextSize=", b"requested="),
                receipt.replace(
                    b"viewport=(0, 0, 30, 30)", b"viewport=(0, 0, 5, 5)"
                ),
                receipt.replace(b"locale=en_US", b"locale=ru_RU"),
            ):
                geometry.write_bytes(invalid)
                with self.assertRaisesRegex(RuntimeError, "Invalid geometry"):
                    APPLE.validate_ios_attachments(directory, "en")
            geometry.write_bytes(receipt)
            with (
                patch.dict(APPLE.os.environ, {"DYAPP_IOS_UI_FIXTURES": "1"}),
                self.assertRaisesRegex(
                    RuntimeError, "ios-profile-share-en-sending"
                ),
            ):
                APPLE.validate_ios_attachments(directory, "en")
            with self.assertRaisesRegex(
                RuntimeError, "ios-profile-share-ru-empty"
            ):
                APPLE.validate_ios_attachments(directory, "ru")
            attachments[4]["suggestedHumanReadableName"] = "unrelated.png"
            manifest.write_text(json.dumps([{"attachments": attachments}]))
            with self.assertRaisesRegex(
                RuntimeError, "ios-profile-share-en-sent"
            ):
                APPLE.validate_ios_attachments(directory, "en")

    def test_failure_attachments_are_compact_and_exported_once(self) -> None:
        with TemporaryDirectory() as temporary:
            reports = Path(temporary)
            bundle = reports / "ios.xcresult"
            bundle.mkdir()
            (reports / "tests.json").write_text(
                json.dumps({"children": [{"result": "Failed"}]})
            )

            def export(arguments: list[str], log: Path) -> None:
                output = Path(arguments[arguments.index("--output-path") + 1])
                output.mkdir()
                entries = []
                for name, failed in (
                    ("failure.png", True),
                    ("failure.txt", True),
                    ("manual.png", False),
                    ("ordinary.png", False),
                ):
                    (output / name).write_text(name)
                    entries.append(
                        {
                            "exportedFileName": name,
                            "isAssociatedWithFailure": failed,
                            "suggestedHumanReadableName": (
                                "Screen at control failure.png"
                                if name == "manual.png"
                                else name
                            ),
                        }
                    )
                (output / "manifest.json").write_text(
                    json.dumps(
                        [
                            {
                                "testIdentifier": "Suite/test",
                                "attachments": entries,
                            }
                        ]
                    )
                )

            with patch.object(LOGS, "run", side_effect=export) as exporter:
                LOGS.export_failure_attachments(reports, bundle)
                LOGS.export_failure_attachments(reports, bundle)
            self.assertEqual(exporter.call_count, 1)
            directory = reports / "attachments" / "failures"
            self.assertEqual(
                sorted(path.name for path in directory.iterdir()),
                ["failure.png", "failure.txt", "manifest.json", "manual.png"],
            )
            manifest = json.loads((directory / "manifest.json").read_text())
            self.assertEqual(manifest[0]["testIdentifier"], "Suite/test")
            self.assertEqual(len(manifest[0]["attachments"]), 3)

    def test_failure_attachments_skip_a_fully_passed_inventory(self) -> None:
        with TemporaryDirectory() as temporary:
            reports = Path(temporary)
            (reports / "tests.json").write_text(
                json.dumps({"children": [{"result": "Passed"}]})
            )
            with patch.object(LOGS, "run") as exporter:
                LOGS.export_failure_attachments(
                    reports, reports / "ios.xcresult"
                )
            exporter.assert_not_called()
