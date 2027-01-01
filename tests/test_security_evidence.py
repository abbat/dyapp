"""C1/C2 evidence is complete and open cells need live tracker aliases."""

import importlib.util
from pathlib import Path
import unittest


ROOT = Path(__file__).parents[1]
SCRIPT = ROOT / "tests/scripts/check-security-evidence.py"
SPEC = importlib.util.spec_from_file_location("security_evidence", SCRIPT)
assert SPEC is not None and SPEC.loader is not None
CHECK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECK)


class SecurityEvidence(unittest.TestCase):
    def setUp(self) -> None:
        self.controls = (ROOT / "docs/security/controls.csv").read_text()
        self.matrix = (ROOT / "docs/security/threat-matrix.csv").read_text()

    def test_repository_catalogues_are_complete(self) -> None:
        CHECK.controls(self.controls)
        CHECK.matrix(self.matrix)
        self.assertEqual(len(CHECK.rows(self.controls)), 88)
        self.assertEqual(len(CHECK.rows(self.matrix)), 78)
        self.assertEqual(
            CHECK.aliases(self.controls, self.matrix),
            {
                "security:masvs-open-controls",
                "security:threat-model-open-cells",
            },
        )

    def test_missing_control_status_fails(self) -> None:
        changed = self.controls.replace(
            ",mitigated,docs/security/untrusted-inputs.csv",
            ",,docs/security/untrusted-inputs.csv",
            1,
        )
        with self.assertRaisesRegex(ValueError, "invalid status"):
            CHECK.controls(changed)

    def test_missing_matrix_cell_fails(self) -> None:
        changed = self.matrix.splitlines()
        changed.pop()
        with self.assertRaisesRegex(ValueError, "matrix mismatch"):
            CHECK.matrix("\n".join(changed))

    def test_open_cell_without_tracker_alias_fails(self) -> None:
        changed = self.matrix.replace(
            "open,tracker:security:threat-model-open-cells",
            "open,untracked follow-up",
            1,
        )
        with self.assertRaisesRegex(ValueError, "no tracker alias"):
            CHECK.matrix(changed)

    def test_missing_evidence_file_fails(self) -> None:
        changed = self.controls.replace(
            "tests/scripts/deb-test.sh", "tests/scripts/missing-evidence.sh", 1
        )
        with self.assertRaisesRegex(ValueError, "missing evidence file"):
            CHECK.controls(changed)

    def test_exempt_rows_do_not_require_existing_files(self) -> None:
        keys = {"status", "evidence"}
        items = [
            {
                "status": "not-applicable",
                "evidence": "tests/scripts/missing.py",
            },
            {
                "status": "out-of-profile",
                "evidence": "tests/scripts/missing.py",
            },
            {
                "status": "open",
                "evidence": (
                    "tracker:security:example tests/scripts/missing.py"
                ),
            },
        ]
        CHECK.common(items, keys)

    def test_mitigation_without_source_link_fails(self) -> None:
        changed = self.controls.replace(
            "mitigated,docs/security/untrusted-inputs.csv and "
            "rust/p2p-net/src/lib/tests.rs canonical bounded decoding",
            "mitigated,reviewed and looks correct",
            1,
        )
        with self.assertRaisesRegex(ValueError, "no source link"):
            CHECK.controls(changed)


if __name__ == "__main__":
    unittest.main()
