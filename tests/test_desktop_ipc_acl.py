"""The bundled desktop bridge has one explicit native IPC grant per command."""

import re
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


if __name__ == "__main__":
    unittest.main()
