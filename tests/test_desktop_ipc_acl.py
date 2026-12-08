"""The bundled desktop bridge has one explicit native IPC grant per command."""

import hashlib
import json
import re
import tomllib
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


class DesktopIpcAclTests(unittest.TestCase):
    def test_only_commands_used_by_the_bundled_bridge_are_granted(
        self,
    ) -> None:
        desktop = ROOT / "clients/desktop"
        bridge = (desktop / "ui/ipc.js").read_text()
        acl = (desktop / "ipc_acl_build.rs").read_text()
        grants = re.findall(r'^    "(\w+)",$', acl, re.M)
        self.assertEqual(len(grants), len(set(grants)))
        self.assertEqual(
            {grant for grant in grants if not grant.startswith("ui_test_")},
            set(re.findall(r"^ \* +([a-z_]+): Command<", bridge, re.M)),
        )
        self.assertNotIn("ui_test_denied", grants)

    def test_all_builds_use_the_shared_local_capability(self) -> None:
        acl = (ROOT / "clients/desktop/ipc_acl_build.rs").read_text()
        self.assertIn('"local":true,"webviews":["main"]', acl)
        self.assertNotIn('"remote"', acl)
        for platform in ("linux", "macos", "windows"):
            with self.subTest(platform=platform):
                build = (ROOT / f"clients/{platform}/build.rs").read_text()
                self.assertIn('include!("../desktop/ipc_acl_build.rs")', build)
                config = json.loads(
                    (ROOT / f"clients/{platform}/tauri.conf.json").read_text()
                )
                self.assertIs(config["app"]["withGlobalTauri"], False)

    def test_shipped_ui_disables_devtools_and_has_no_html_sinks(self) -> None:
        for platform in ("linux", "macos", "windows"):
            with self.subTest(platform=platform):
                config = json.loads(
                    (ROOT / f"clients/{platform}/tauri.conf.json").read_text()
                )
                self.assertIs(
                    config["app"]["security"]["freezePrototype"], True
                )
                windows = config["app"]["windows"]
                self.assertTrue(windows)
                for window in windows:
                    self.assertIs(window["devtools"], False, window["label"])
                manifest = tomllib.loads(
                    (ROOT / f"clients/{platform}/Cargo.toml").read_text()
                )
                tauri = manifest["dependencies"]["tauri"]
                self.assertNotIn("devtools", tauri.get("features", []))
                for features in manifest["features"].values():
                    self.assertNotIn("tauri/devtools", features)

        sink = re.compile(
            r"\b(?:innerHTML|outerHTML)\s*=|\binsertAdjacentHTML\s*\(|"
            r"\bdocument\.write(?:ln)?\s*\(|\b(?:eval|Function)\s*\(|"
            r"\bsrcdoc\s*=|\bsetAttribute\s*\(\s*['\"](?i:srcdoc)['\"]",
        )
        ui = ROOT / "clients/desktop/ui"
        for source in ui.rglob("*.js"):
            relative = source.relative_to(ui)
            with self.subTest(source=relative):
                text = source.read_text()
                if relative == Path("vendor/tauri-2.12.0/core.js"):
                    # The pinned vendor comment describes native code.
                    text = text.replace("to `eval()` the callback", "")
                self.assertIsNone(sink.search(text))
        for source in ui.rglob("*.html"):
            with self.subTest(source=source.relative_to(ui)):
                self.assertIsNone(
                    re.search(r"\bsrcdoc\s*=", source.read_text(), re.I)
                )

    def test_pinned_tauri_vendor_files_match_the_published_package(
        self,
    ) -> None:
        vendor = ROOT / "clients/desktop/ui/vendor/tauri-2.12.0"
        expected = {
            "core.js": (
                "9ec3f310ca2e8450a186592d28dcbf00"
                "5a5404d23f34d0ea775f86fe3d5d93a3"
            ),
            "core.d.ts": (
                "5f32c4bd93cd5c24bd3254bf3b505564"
                "a2e783ea221f0d678ae15b9c9ab62230"
            ),
            "LICENSE-MIT": (
                "9dd42ea92cff2ede5cd477cbfcce051b"
                "2d0115c0ac7f368ee88cb545055dff1d"
            ),
            "external/tslib/tslib.es6.js": (
                "88571c39817ebe327cfb45cf2d5ff9e6"
                "8c544523d526f09ac2cc99acfc8fcf1b"
            ),
        }
        for path, digest in expected.items():
            with self.subTest(path=path):
                self.assertEqual(
                    hashlib.sha256((vendor / path).read_bytes()).hexdigest(),
                    digest,
                )


if __name__ == "__main__":
    unittest.main()
