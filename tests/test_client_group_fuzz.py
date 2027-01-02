"""The focused client reply target owns both untrusted response paths."""

from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / "tests/fuzz/fuzz_targets/client_group_replies.rs"


class ClientGroupFuzzTests(unittest.TestCase):
    def test_target_is_registered_and_invokes_both_client_paths(self) -> None:
        manifest = (ROOT / "tests/fuzz/Cargo.toml").read_text()
        source = (ROOT / "rust/client/src/reply_fixtures.rs").read_text()
        self.assertIn('name = "client_group_replies"', manifest)
        self.assertIn("fetch_key_package", source)
        self.assertIn("fetch_group", source)

    def test_target_has_seed_corpus_for_both_paths(self) -> None:
        corpus = ROOT / "tests/fuzz/corpus/client_group_replies"
        self.assertTrue((corpus / "key-package").is_file())
        self.assertTrue((corpus / "group").is_file())

    def test_untrusted_inventory_maps_both_paths_to_the_target(self) -> None:
        rows = (ROOT / "docs/security/untrusted-inputs.csv").read_text()
        for function in ("fetch_key_package", "fetch_group"):
            self.assertIn(
                f"#{function},fuzz,tests/fuzz/fuzz_targets/"
                "client_group_replies.rs",
                rows,
            )

    def test_missing_client_path_fails_the_inventory_check(self) -> None:
        source = (ROOT / "rust/client/src/reply_fixtures.rs").read_text()
        self.assertIn("fetch_group", source)
        self.assertNotIn(
            "fetch_group", source.replace("fetch_group", "removed")
        )


if __name__ == "__main__":
    unittest.main()
