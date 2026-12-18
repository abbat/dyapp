"""Exercise macOS application assembly without native compilation."""

import hashlib
import importlib.util
import json
from pathlib import Path
import plistlib
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "macos_bundle", ROOT / "tools/scripts/build-macos-client.py"
)
assert SPEC and SPEC.loader
BUILD = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = BUILD
SPEC.loader.exec_module(BUILD)


class MacBundleTests(unittest.TestCase):
    def test_bundle_contains_executable_identity_and_camera_locales(
        self,
    ) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            binary = root / "binary"
            binary.write_bytes(b"native fixture")
            binary.chmod(0o755)
            destination = root / "DYApp.app"
            config = BUILD.settings()
            BUILD.bundle(binary, destination, config)
            contents = destination / "Contents"
            metadata = plistlib.loads((contents / "Info.plist").read_bytes())
            self.assertEqual(metadata["CFBundleIdentifier"], config.identifier)
            self.assertEqual(metadata["LSMinimumSystemVersion"], "12.0")
            self.assertEqual(metadata["CFBundleExecutable"], "dyapp-macos")
            executable = contents / "MacOS/dyapp-macos"
            self.assertEqual(executable.read_bytes(), binary.read_bytes())
            self.assertTrue(executable.stat().st_mode & 0o111)
            self.assertTrue((contents / "Resources/icon.icns").is_file())
            for locale in ("en", "ru"):
                expected = json.dumps(
                    BUILD.camera_description(locale), ensure_ascii=False
                )
                strings = (
                    contents / f"Resources/{locale}.lproj/InfoPlist.strings"
                )
                self.assertIn(expected, strings.read_text())
            with self.assertRaisesRegex(ValueError, "output exists"):
                BUILD.bundle(binary, destination, config)

    def test_reproducible_link_is_scoped_to_arm64_release(self) -> None:
        with (
            tempfile.TemporaryDirectory(dir=ROOT / "build") as directory,
            patch.object(BUILD, "run") as run,
            patch.object(BUILD.platform, "machine", return_value="arm64"),
        ):
            logs = Path(directory)
            BUILD.compile_app("release", True, "", logs)
            BUILD.compile_app("release", False, "", logs)
            BUILD.compile_app("debug", False, "ui-smoke", logs)
        arm, intel, _, host, debug = [
            call.args[0] for call in run.call_args_list
        ]
        for command in (arm, host):
            self.assertEqual(command[1], "rustc")
            self.assertEqual(
                command[-5:],
                [
                    "--bin",
                    "dyapp-macos",
                    "--",
                    "-C",
                    "link-arg=-Wl,-reproducible,-objc_stubs_small",
                ],
            )
        for command in (intel, debug):
            self.assertEqual(command[1], "build")
            self.assertNotIn(
                "link-arg=-Wl,-reproducible,-objc_stubs_small", command
            )

    def test_build_rejects_incomplete_universal_binary(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            with (
                patch.object(BUILD.platform, "system", return_value="Darwin"),
                patch.object(
                    BUILD, "compile_app", return_value=root / "binary"
                ),
                patch.object(
                    BUILD.subprocess,
                    "run",
                    return_value=subprocess.CompletedProcess(
                        [], 0, "arm64", ""
                    ),
                ),
            ):
                with self.assertRaisesRegex(
                    ValueError, "architecture check failed"
                ):
                    BUILD.build("release", True, "", root / "DYApp.app", root)
            self.assertFalse((root / "DYApp.app").exists())

    def test_build_retains_evidence_for_unreadable_native_binary(self) -> None:
        temporary = ROOT / "build"
        temporary.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=temporary) as directory:
            root = Path(directory)
            binary = root / "dyapp-macos"
            truncated = bytes.fromhex("cffaedfe")
            binary.write_bytes(truncated)
            with (
                patch.object(BUILD.platform, "system", return_value="Darwin"),
                patch.object(BUILD.platform, "machine", return_value="arm64"),
                patch.object(BUILD, "compile_app", return_value=binary),
                patch.object(
                    BUILD.subprocess,
                    "run",
                    return_value=subprocess.CompletedProcess(
                        [], 1, "", "can't figure out the architecture type"
                    ),
                ),
            ):
                with self.assertRaisesRegex(
                    ValueError, "architecture check failed"
                ):
                    BUILD.build("debug", False, "", root / "DYApp.app", root)
            evidence = json.loads(
                (root / "executable-architecture.json").read_text()
            )
            self.assertEqual(evidence["magic"], "cffaedfe")
            self.assertEqual(evidence["size"], len(truncated))
            self.assertEqual(
                evidence["sha256"], hashlib.sha256(truncated).hexdigest()
            )
            self.assertEqual(evidence["expected"], ["arm64"])
            self.assertEqual(evidence["lipo_exit"], 1)
            self.assertIn("architecture type", evidence["lipo_stderr"])
            self.assertFalse((root / "DYApp.app").exists())


if __name__ == "__main__":
    unittest.main()
