"""Android staged-source dependency regressions."""

import unittest
from pathlib import Path


class AndroidSourceCopyTests(unittest.TestCase):
    def test_workspace_patch_sources_are_copied_with_the_root_manifest(
        self,
    ) -> None:
        script = (
            Path(__file__).resolve().parents[1]
            / "tests/scripts/android-test-in-container.sh"
        ).read_text()
        copy = next(
            line
            for line in script.splitlines()
            if "cp -a /app/Cargo.toml" in line
        )
        self.assertIn("/app/rust", copy)
        self.assertIn("/app/vendor", copy)


if __name__ == "__main__":
    unittest.main()
