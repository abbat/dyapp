"""Apple package structure is checked without native SDKs in Docker."""

import importlib.util
import json
import plistlib
import stat
import struct
import subprocess
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "apple_package", ROOT / "tools/scripts/package-apple-release.py"
)
assert SPEC is not None and SPEC.loader is not None, (
    "Python source loader is unavailable"
)
CHECK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECK)


def app_fixture(root: "Path", target: "str") -> "tuple[Path, Path]":
    app = root / "DYApp.app"
    content = app if target == "ios" else app / "Contents"
    binary = (
        content / "DYApp" if target == "ios" else (content / "MacOS" / "DYApp")
    )
    binary.parent.mkdir(parents=True)
    binary.write_bytes(b"executable fixture")
    binary.chmod(0o755)
    (content / "Info.plist").write_bytes(
        plistlib.dumps(
            {
                "CFBundleExecutable": "DYApp",
                "DTPlatformName": CHECK.PLATFORMS[target][0],
            }
        )
    )
    return app, binary


class ApplePackages(unittest.TestCase):
    def test_release_artifact_upload_includes_only_its_archive(self) -> None:
        workflow = yaml.safe_load(
            (ROOT / ".github/workflows/release.yml").read_text()
        )
        apple = workflow["jobs"]["apple"]
        upload = next(
            step["with"]
            for step in apple["steps"]
            if step.get("with", {}).get("name")
            == "apple-${{ matrix.platform }}-unsigned"
        )
        with tempfile.TemporaryDirectory(dir=ROOT / "build") as directory:
            for target in apple["strategy"]["matrix"]["include"]:
                platform, suffix = target["platform"], target["suffix"]
                output = Path(directory) / f"release-{platform}"
                output.mkdir()
                archive = output / f"dyapp-0.0.1-{suffix}"
                archive.touch()
                (output / "dyapp-macos-universal").touch()
                pattern = (
                    upload["path"]
                    .replace("${{ runner.temp }}/", "")
                    .replace("${{ matrix.platform }}", platform)
                    .replace("${{ matrix.suffix }}", suffix)
                )
                self.assertEqual(
                    list(Path(directory).glob(pattern)), [archive]
                )

    def test_layout_modes_and_internal_links(self) -> None:
        for target in CHECK.PLATFORMS:
            with tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                app, binary = app_fixture(root, target)
                (binary.parent / "alias").symlink_to(binary.name)
                output = root / "app.zip"
                CHECK.package(app, target, output, CHECK.PLATFORMS[target][1])
                prefix = "Payload/" if target == "ios" else ""
                relative = binary.relative_to(app).as_posix()
                name = prefix + "DYApp.app/" + relative
                with zipfile.ZipFile(output) as archive:
                    item = archive.getinfo(name)
                    self.assertEqual(item.date_time, (1980, 1, 1, 0, 0, 0))
                    self.assertTrue(item.external_attr >> 16 & stat.S_IXUSR)
                    link_name = name.rsplit("/", 1)[0] + "/alias"
                    link = archive.getinfo(link_name)
                    self.assertTrue(stat.S_ISLNK(link.external_attr >> 16))
                    self.assertEqual(archive.read(link), b"DYApp")

    def test_rejects_simulator_and_executable_path_traversal(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            app, _ = app_fixture(Path(directory), "ios")
            for platform, executable, cause in (
                ("iphonesimulator", "DYApp", "platform"),
                ("iphoneos", "../secret", "basename"),
            ):
                (app / "Info.plist").write_bytes(
                    plistlib.dumps(
                        {
                            "CFBundleExecutable": executable,
                            "DTPlatformName": platform,
                        }
                    )
                )
                with self.assertRaisesRegex(ValueError, cause):
                    CHECK.executable(app, "ios")

    def test_ios_package_rejects_debug_file_sharing_keys(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            app, _ = app_fixture(root, "ios")
            plist = app / "Info.plist"
            metadata = plistlib.loads(plist.read_bytes())
            output = root / "app.ipa"
            for key in (
                "UIFileSharingEnabled",
                "LSSupportsOpeningDocumentsInPlace",
            ):
                with self.subTest(key=key):
                    plist.write_bytes(
                        plistlib.dumps(dict(metadata, **{key: True}))
                    )
                    with self.assertRaisesRegex(
                        ValueError, "Debug Files-sharing"
                    ):
                        CHECK.package(app, "ios", output, {"arm64"})
                    self.assertFalse(output.exists())

    def test_wrong_architecture_missing_binary_and_symlink_escape(
        self,
    ) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            app, binary = app_fixture(root, "ios")
            output = root / "app.ipa"
            with self.assertRaises(ValueError):
                CHECK.package(app, "ios", output, {"x86_64"})
            with self.assertRaises((ValueError, FileNotFoundError)):
                CHECK.executable(app, "macos")
            (app / "outside").symlink_to(root / "secret")
            with self.assertRaises(ValueError):
                CHECK.package(app, "ios", output, {"arm64"})
            binary.write_bytes(b"")
            with self.assertRaisesRegex(ValueError, "empty"):
                CHECK.executable(app, "ios")
            binary.write_bytes(b"fixture")
            binary.chmod(0o644)
            with self.assertRaisesRegex(ValueError, "not executable"):
                CHECK.executable(app, "ios")

    def test_ios_ipa_rejects_missing_primary_icon(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            app, _ = app_fixture(root, "ios")
            plist = app / "Info.plist"
            metadata = plistlib.loads(plist.read_bytes())
            metadata["CFBundleIcons"] = {
                "CFBundlePrimaryIcon": {
                    "CFBundleIconName": "AppIcon",
                    "CFBundleIconFiles": ["AppIcon60x60"],
                },
            }
            plist.write_bytes(plistlib.dumps(metadata))
            (app / "Assets.car").write_bytes(b"BOMStore")
            negative = root / "missing-icon.ipa"
            CHECK.package(app, "ios", negative, {"arm64"})
            with self.assertRaisesRegex(ValueError, "primary icon resource"):
                CHECK.verify_ios_icon(negative)
            (app / "AppIcon60x60@2x.png").write_bytes(b"\x89PNG\r\n\x1a\n")
            positive = root / "with-icon.ipa"
            CHECK.package(app, "ios", positive, {"arm64"})
            CHECK.verify_ios_icon(positive)

    def test_reproducibility_reports_changed_archive_members(self) -> None:
        spec = importlib.util.spec_from_file_location(
            "native_release", ROOT / "tests/scripts/compare-native-release.py"
        )
        assert spec is not None and spec.loader is not None
        release = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(release)
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            first, second = root / "first.ipa", root / "second.ipa"
            entry = "Payload/DYApp.app/DYApp"
            for path in (first, second):
                with zipfile.ZipFile(path, "w") as archive:
                    archive.writestr(zipfile.ZipInfo(entry), b"same")
            self.assertTrue(release.compare(first, second)["identical"])
            with zipfile.ZipFile(second, "w") as archive:
                archive.writestr(zipfile.ZipInfo(entry), b"changed")
            report = release.compare(first, second)
            self.assertFalse(report["identical"])
            self.assertIn(entry, report["changed_members"])
            for path in (first, second):
                path.write_bytes(b"")
            with self.assertRaisesRegex(ValueError, "Empty release artifact"):
                release.compare(first, second)

    def test_reproducibility_reports_every_missing_replica_input(self) -> None:
        with tempfile.TemporaryDirectory(dir=ROOT / "build") as directory:
            first = Path(directory) / "reproducible-ios-1"
            first.mkdir()
            (first / "DYApp-unsigned.ipa").write_bytes(b"fixture")
            result = subprocess.run(
                [
                    sys.executable,
                    "-B",
                    str(ROOT / "tests/scripts/compare-native-release.py"),
                    "ios",
                    directory,
                ],
                capture_output=True,
                text=True,
                check=False,
                timeout=10,
            )
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertEqual(
            json.loads(result.stdout)["missing"],
            [
                "reproducible-ios-1/libdyapp_ffi.a",
                "reproducible-ios-2/DYApp-unsigned.ipa",
                "reproducible-ios-2/libdyapp_ffi.a",
            ],
        )

    def test_ios_ipa_hardening(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            app, binary = app_fixture(root, "ios")
            for flags, cause in (
                (0x200000, None),
                (0, "position-independent"),
                (0x220000, "stack execution"),
            ):
                with self.subTest(flags=flags):
                    binary.write_bytes(
                        struct.pack(
                            "<8I", 0xFEEDFACF, 0x0100000C, 0, 2, 0, 0, flags, 0
                        )
                    )
                    output = root / f"{flags}.ipa"
                    CHECK.package(app, "ios", output, {"arm64"})
                    if cause is None:
                        CHECK.verify_ios_hardening(output, binary.name)
                    else:
                        with self.assertRaisesRegex(ValueError, cause):
                            CHECK.verify_ios_hardening(output, binary.name)

    def test_macos_zip_icon(self) -> None:
        spec = importlib.util.spec_from_file_location(
            "macos_icon", ROOT / "tests/scripts/check-macos-icon.py"
        )
        assert spec is not None and spec.loader is not None
        icon = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(icon)
        icns = ROOT / "clients/macos/icons/icon.icns"
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            app, _ = app_fixture(root, "macos")
            plist = app / "Contents/Info.plist"
            metadata = plistlib.loads(plist.read_bytes())
            resources = app / "Contents/Resources"
            resources.mkdir()
            for name, setup, cause in (
                ("good", {"CFBundleIconFile": "icon"}, None),
                ("unnamed", {}, "no CFBundleIconFile"),
                ("missing", {"CFBundleIconFile": "other"}, "other.icns"),
                ("stale", {"CFBundleIconFile": "old.icns"}, "differs"),
            ):
                plist.write_bytes(plistlib.dumps({**metadata, **setup}))
                (resources / "icon.icns").write_bytes(icns.read_bytes())
                (resources / "old.icns").write_bytes(b"icns")
                output = root / f"{name}.zip"
                CHECK.package(app, "macos", output, {"arm64", "x86_64"})
                found = icon.problem(output, icns)
                if cause is None:
                    self.assertIsNone(found, name)
                else:
                    self.assertIn(cause, found or "", name)


if __name__ == "__main__":
    unittest.main()
