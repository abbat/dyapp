"""API37 reuses artifacts with isolated device state and visible failures."""

from ipaddress import ip_address, ip_network
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

import yaml

ROOT = Path(__file__).resolve().parents[1]


def mounts(volumes: list[str]) -> dict[str, list[str]]:
    pairs = (item.split(":") for item in volumes)
    return {parts[1]: parts for parts in pairs}


class AndroidPermissionCi(unittest.TestCase):
    def setUp(self) -> None:
        self.config = yaml.safe_load(
            (ROOT / "tests/docker/compose.ui.yml").read_text()
        )
        self.services = self.config["services"]

    def test_platforms_share_only_the_built_artifacts(self) -> None:
        legacy = self.services["android-emulator"]
        modern = self.services["android-permission-emulator"]
        old, new = mounts(legacy["volumes"]), mounts(modern["volumes"])
        for target in ("/avd", "/reports"):
            self.assertNotEqual(old[target][0], new[target][0])
        self.assertEqual(old["/app/build"][0], new["/app/build"][0])
        self.assertEqual(new["/app/build"][-1], "ro")
        self.assertEqual(legacy["healthcheck"], modern["healthcheck"])
        image = modern["environment"]["DYAPP_EMULATOR_IMAGE"]
        self.assertTrue(image.startswith("system-images;android-37."))
        self.assertTrue(self.config["networks"]["android-ui"]["internal"])

    def test_non_lan_control_is_owned_internal_and_unprivileged(self) -> None:
        modern = self.services["android-permission-emulator"]
        name = "android-permission-public"
        address = modern["networks"][name]["ipv4_address"]
        config = self.config["networks"][name]
        subnet = ip_network(config["ipam"]["config"][0]["subnet"])
        self.assertEqual(str(subnet), "198.51.100.0/24")
        self.assertIn(ip_address(address), subnet)
        self.assertTrue(config["internal"])
        self.assertEqual(modern["cap_drop"], ["ALL"])
        self.assertNotIn("cap_add", modern)
        self.assertNotIn("ports", modern)
        self.assertEqual(set(modern["networks"]), {"android-ui", name})
        self.assertNotIn(name, self.services["android-emulator"]["networks"])
        self.assertNotIn(
            name, self.services["android-permission-test"]["networks"]
        )
        self.assertEqual(
            set(json.loads(modern["environment"]["DYAPPD_LISTEN"])),
            {"127.0.0.1:33445", f"{address}:33445"},
        )
        runner = (
            ROOT / "tests/scripts/android-test-in-container.sh"
        ).read_text()
        self.assertIn(f'"{address}:33445"', runner)

    def test_reports_and_transport_follow_the_owned_device(
        self,
    ) -> None:
        service = self.services["android-permission-test"]
        dependency = next(iter(service["depends_on"]))
        self.assertEqual(
            service["depends_on"][dependency]["condition"], "service_healthy"
        )
        self.assertEqual(
            service["environment"]["ADB_SERVER_SOCKET"],
            f"tcp:{dependency}:5037",
        )
        self.assertEqual(
            mounts(service["volumes"])["/reports"],
            mounts(self.services[dependency]["volumes"])["/reports"],
        )
        self.assertEqual(service["command"][-1], "permissions")

    def test_both_devices_receive_the_same_kvm_access(self) -> None:
        overlay = yaml.safe_load(
            (ROOT / "tests/docker/compose.kvm.yml").read_text()
        )
        services = overlay["services"]
        self.assertEqual(
            services["android-emulator"],
            services["android-permission-emulator"],
        )

    def test_emulator_lanes_share_packages_but_run_in_parallel(self) -> None:
        workflow = yaml.safe_load(
            (ROOT / ".github/workflows/ci.yml").read_text()
        )
        lanes = workflow["jobs"]["docker-emulators"]
        self.assertEqual(lanes["needs"], "docker")
        self.assertFalse(lanes["strategy"]["fail-fast"])
        matrix = lanes["strategy"]["matrix"]["include"]
        self.assertEqual(
            {item["lane"]: item.get("phase") for item in matrix},
            {
                "android-emulator": "primary",
                "android-lifecycle": "lifecycle",
                "android-permissions": None,
            },
        )
        self.assertEqual(
            {item["lane"]: item["budget"] for item in matrix},
            {
                "android-emulator": 37,
                "android-lifecycle": 30,
                "android-permissions": 15,
            },
        )
        self.assertIn("docker-emulators", workflow["jobs"]["summary"]["needs"])
        build = workflow["jobs"]["docker"]["steps"]
        packages = next(
            step
            for step in build
            if step.get("with", {}).get("name") == "android-runtime-packages"
        )
        self.assertIn(
            "build/android-build/debug/dyappd", packages["with"]["path"]
        )
        self.assertIn("app-debug-androidTest.apk", packages["with"]["path"])
        for lane in lanes["steps"]:
            if lane.get("name") == "test":
                self.assertEqual(lane["env"]["DYAPP_ANDROID_SKIP_BUILD"], "1")

    def test_native_accessibility_audits_run_only_on_the_api37_lane(
        self,
    ) -> None:
        source_root = (
            ROOT / "clients/android/app/src/androidTest/kotlin/com/dyapp"
        )
        source = (source_root / "AccessibilityAuditTests.kt").read_text()
        self.assertEqual(source.count("@SdkSuppress(minSdkVersion = 37)"), 2)
        self.assertIn("enableAccessibilityChecks()", source)
        self.assertIn("AccessibilityViewCheckException", source)
        self.assertIn('"settings-identities"', source)
        self.assertIn('hasTestTag("search-retry")).performScrollTo()', source)
        self.assertNotIn("hasTestTag(tag)).performScrollTo()", source)
        runner = (
            ROOT / "tests/scripts/android-lan-permission-phases.sh"
        ).read_text()
        self.assertIn("NativeAccessibilityAuditTests", runner)
        self.assertIn("AccessibilityAuditFixtureTests", runner)
        self.assertEqual(runner.count("android_accessibility_receipt.py"), 2)
        ordinary = (
            ROOT / "tests/scripts/android-test-in-container.sh"
        ).read_text()
        self.assertIn(
            "phase_only+=,com.dyapp.NativeAccessibilityAuditTests", ordinary
        )
        gradle = (ROOT / "clients/android/app/build.gradle").read_text()
        self.assertIn("ui-test-junit4-accessibility", gradle)
        settings_root = ROOT / "clients/android/app/src/main/kotlin/com/dyapp"
        settings = (settings_root / "SettingsFrame.kt").read_text()
        self.assertIn(
            'Modifier.size(48.dp).testTag("settings-back")', settings
        )
        self.assertIn(
            "Modifier.fillMaxWidth().heightIn(min = 48.dp)", settings
        )
        language = (settings_root / "LanguagePicker.kt").read_text()
        self.assertIn(
            "Modifier.fillMaxWidth().heightIn(min = 48.dp)", language
        )
        appearance = (settings_root / "Appearance.kt").read_text()
        self.assertIn(
            "Modifier.fillMaxWidth().heightIn(min = 48.dp)", appearance
        )

    def test_invalid_native_accessibility_receipts_are_rejected(self) -> None:
        script = ROOT / "tests/scripts/android_accessibility_receipt.py"
        cases = [
            (
                "journey",
                {"sdk": 37, "states": ["app-ready"], "complete": False},
            ),
            ("fixture", {"sdk": 37, "negative_observed": False}),
        ]
        with tempfile.TemporaryDirectory(dir=ROOT / "build") as directory:
            for kind, value in cases:
                path = Path(directory) / f"{kind}.json"
                path.write_text(json.dumps(value))
                result = subprocess.run(
                    ["python3", "-B", str(script), kind, str(path)],
                    check=False,
                    capture_output=True,
                    text=True,
                )
                self.assertNotEqual(result.returncode, 0, result.stdout)


if __name__ == "__main__":
    unittest.main()
