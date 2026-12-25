"""B2 mutation score over cargo-mutants shards."""

import typing


import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

if typing.TYPE_CHECKING:
    import fixture_contracts as fc


ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "tests/scripts/check-mutants.py"
SPEC = importlib.util.spec_from_file_location("check_mutants", SCRIPT)
assert SPEC is not None and SPEC.loader is not None, (
    "Python source loader is unavailable"
)
CHECK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECK)
SPEC = importlib.util.spec_from_file_location(
    "repository_skips", ROOT / "tests/scripts/check-repository.py"
)
assert SPEC is not None and SPEC.loader is not None, (
    "Python source loader is unavailable"
)
REPOSITORY = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(REPOSITORY)


def shard(
    caught: "int", timeout: "int", missed: "int", unviable: int = 0
) -> "fc.Shard":
    return {
        "caught": caught,
        "timeout": timeout,
        "missed": missed,
        "unviable": unviable,
    }


class Mutants(unittest.TestCase):
    def test_score_sums_shards_and_counts_timeouts_as_caught(self) -> None:
        percentage, counts = CHECK.score([shard(6, 1, 2, 5), shard(1, 0, 0)])
        self.assertEqual(percentage, 80.0)
        self.assertEqual(counts, {"caught": 7, "timeout": 1, "missed": 2})
        with self.assertRaises(ValueError):
            CHECK.score([shard(0, 0, 0, 3)])

    def test_score_below_the_baseline_fails(self) -> None:
        with self.assertRaisesRegex(ValueError, "80.0% < baseline 80.5%"):
            CHECK.check([shard(8, 0, 2)], 80.5)
        self.assertIn(
            "Raise [mutants] score in tests/scripts/baselines.toml to 80.0",
            CHECK.check([shard(8, 0, 2)], 79.5),
        )

    def test_package_with_only_unviable_mutants_fails(self) -> None:
        def outcome(package: "str", summary: "str") -> "fc.Outcome":
            return {
                "scenario": {"Mutant": {"package": package}},
                "summary": summary,
            }

        report: "fc.Shard" = {
            **shard(8, 0, 2, 2),
            "outcomes": [
                {"scenario": "Baseline", "summary": "Success"},
                outcome("a", "Unviable"),
                outcome("a", "CaughtMutant"),
                outcome("b", "Unviable"),
            ],
        }
        with self.assertRaisesRegex(ValueError, "Every mutant in b is"):
            CHECK.check([report], 70)
        report["outcomes"][-1]["summary"] = "MissedMutant"
        self.assertIn("80.0%", CHECK.check([report], 70))

    def test_missed_invariant_mutant_fails_regardless_of_the_score(
        self,
    ) -> None:
        def outcome(
            file: "str", function: "str", summary: "str", line: int = 1
        ) -> "fc.Outcome":
            return {
                "scenario": {
                    "Mutant": {
                        "name": f"{file}:{line}:1: replace in {function}",
                        "package": "p",
                        "file": file,
                        "function": {"function_name": function},
                    }
                },
                "summary": summary,
            }

        scope = {"a.rs": "^verify$", "b.rs": ""}
        report: "fc.Shard" = {
            **shard(9, 1, 1),
            "outcomes": [
                outcome("a.rs", "verify", "CaughtMutant"),
                outcome("a.rs", "verify_more", "MissedMutant"),
                outcome("b.rs", "any", "Timeout"),
                outcome("c.rs", "verify", "MissedMutant"),
            ],
        }
        self.assertIn("90.9%", CHECK.check([report], 50, scope))
        report["outcomes"].append(outcome("b.rs", "any", "MissedMutant", 7))
        with self.assertRaisesRegex(
            ValueError, "invariant mutants:\nb.rs:7:1"
        ):
            CHECK.check([report], 50, scope)
        with self.assertRaisesRegex(ValueError, "match no mutant: d.rs"):
            CHECK.check([report], 50, scope | {"d.rs": ""})

    def test_cli_reads_shards_and_the_repository_baseline(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=build) as directory:
            report = Path(directory) / "outcomes.json"
            data = {
                **shard(1, 0, 0),
                "end_time": "2026-12-09T22:09:01Z",
                "outcomes": [{"scenario": "Baseline", "summary": "Success"}],
            }
            report.write_text(json.dumps(data))
            result = subprocess.run(
                [sys.executable, "-B", str(SCRIPT), "--raw", str(report)],
                capture_output=True,
                text=True,
                check=False,
            )
        # The repository's invariant scope applies; these outcomes miss it.
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(
            "rust/bootstrap/src/media_repair.rs", result.stdout + result.stderr
        )

    def test_cli_rejects_a_shard_with_a_failed_baseline(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=build) as directory:
            report = Path(directory) / "outcomes.json"
            report.write_text(
                json.dumps(
                    {
                        **shard(0, 0, 0),
                        "outcomes": [
                            {"scenario": "Baseline", "summary": "Failure"},
                        ],
                    }
                )
            )
            result = subprocess.run(
                [sys.executable, "-B", str(SCRIPT), "--raw", str(report)],
                capture_output=True,
                text=True,
                check=False,
            )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(
            f"{report}: expected one successful mutation baseline",
            result.stdout + result.stderr,
        )

    def test_cli_rejects_incomplete_shard_after_baseline(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=build) as directory:
            report = Path(directory) / "outcomes.json"
            report.write_text(
                json.dumps(
                    {
                        **shard(1, 0, 0),
                        "end_time": None,
                        "outcomes": [
                            {"scenario": "Baseline", "summary": "Success"},
                        ],
                    }
                )
            )
            result = subprocess.run(
                [sys.executable, "-B", str(SCRIPT), "--raw", str(report)],
                capture_output=True,
                text=True,
                check=False,
            )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(
            f"{report}: mutation shard did not finish",
            result.stdout + result.stderr,
        )

    def test_windows_free_space_filter_retains_native_coverage(self) -> None:
        script = (ROOT / "tests/scripts/rust-check.sh").read_text()
        storage = (ROOT / "rust/bootstrap/src/storage.rs").read_text()
        workflow = (ROOT / ".github/workflows/ci.yml").read_text()
        self.assertIn(
            "rust-test -- cargo test --locked -p dyapp-bootstrap "
            "storage::tests::free_space",
            workflow,
        )
        self.assertIn("replace free_platform(_with)? -> Result<u64>", script)
        self.assertIn(
            "free_space_reports_caller_available_bytes_under_quota", storage
        )

    def test_mutants_attributes_need_a_reason(self) -> None:
        text = (
            "#[mutants::skip]\nfn a() {}\n"
            "// Returning false would hang the loop.\n"
            "#[mutants::skip]\nfn b() {}\n"
            "#[cfg_attr(test, mutants::skip)] // hangs\nfn c() {}\n"
            '    #[mutants::exclude_re("with 0")]\nfn d() {}\n'
        )
        self.assertEqual(
            REPOSITORY.skip_errors(
                {"rust/x/src/lib.rs": text, "notes.md": "#[mutants::skip]\n"}
            ),
            [
                "rust/x/src/lib.rs:1: mutants attribute without a reason",
                "rust/x/src/lib.rs:8: mutants attribute without a reason",
            ],
        )


if __name__ == "__main__":
    unittest.main()
