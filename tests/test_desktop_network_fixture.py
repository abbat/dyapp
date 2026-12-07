"""The native network fixture has the same wire bytes on every platform."""

import importlib.util
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]


class DesktopNetworkFixtureTests(unittest.TestCase):
    def test_required_smoke_node_cannot_fall_back_to_offline(self) -> None:
        from desktop_smoke_native import smoke_node

        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=build) as directory:
            root = Path(directory)
            executable = root / "app" / "dyapp-windows.exe"
            node = root / "dyappd.exe"
            with patch.dict(os.environ, {"DYAPP_SMOKE_NODE": str(node)}):
                with self.assertRaisesRegex(
                    RuntimeError, "smoke node is missing"
                ):
                    smoke_node(executable)
                node.touch()
                self.assertEqual(smoke_node(executable), node.resolve())
            with (
                patch.dict(os.environ, clear=True),
                patch.object(sys, "platform", "win32"),
            ):
                self.assertIsNone(smoke_node(executable))
                executable.parent.mkdir()
                adjacent = executable.with_name("dyappd.exe")
                adjacent.touch()
                self.assertEqual(smoke_node(executable), adjacent.resolve())

    def test_proof_checkpoint_requires_the_emitted_signal(self) -> None:
        from desktop_smoke_native import _wait_profile_checkpoint

        read, write = os.pipe()
        try:
            os.write(write, b"UI_SMOKE_PROFILE_CURSOR\n")
        finally:
            os.close(write)
        try:
            _wait_profile_checkpoint(read)
            with self.assertRaisesRegex(
                RuntimeError, "exited before proof checkpoint"
            ):
                _wait_profile_checkpoint(read)
        finally:
            os.close(read)

    def test_mixed_setup_ignores_windows_text_newline_translation(
        self,
    ) -> None:
        spec = importlib.util.spec_from_file_location(
            "desktop_fixture", ROOT / "tests/scripts/desktop-smoke.py"
        )
        assert spec is not None and spec.loader is not None
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        driver = object.__new__(module.DesktopSmoke)
        write_text = Path.write_text

        def windows_text(path: Path, text: str) -> int:
            return write_text(path, text, newline="\r\n")

        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            with (
                patch.object(Path, "write_text", windows_text),
                patch.object(
                    driver,
                    "case",
                    side_effect=RuntimeError("native launch intercepted"),
                ),
                self.assertRaisesRegex(
                    RuntimeError, "native launch intercepted"
                ),
            ):
                driver.mixed(root, "first")
            self.assertEqual(
                (root / "node-config/network").read_bytes(),
                b"dyapp-network 1\nname \n",
            )


if __name__ == "__main__":
    unittest.main()
