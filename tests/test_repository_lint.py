"""Tracker-ID and commit-message checks of check-repository.py."""

import importlib.util
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "check_repository", ROOT / "tests/scripts/check-repository.py"
)
assert SPEC is not None and SPEC.loader is not None, (
    "Python source loader is unavailable"
)
CHECK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECK)

ALLOWED = {"dyapp-ffi"}
# Built at run time so this file itself passes the tracker-ID scan.
ID, CHILD = "dyapp-" + "ab1c", "dyapp-" + "x1lu.2"
TRAILER = "\n\nCo-Authored-By: Claude <noreply@anthropic.com>\n"


class Lint(unittest.TestCase):
    def errors(self, message: "str") -> "str":
        return " ".join(CHECK.message_errors(message, ALLOWED))

    def test_tracker_ids(self) -> None:
        text = f"see {ID}, {CHILD} and dyapp-ffi, dyapp-p2p-net"
        self.assertEqual(CHECK.bead_ids(text, ALLOWED), [ID, CHILD])

    def test_good_messages(self) -> None:
        for subject in (
            "Add a check",
            "ci: Pin the image",
            "test(bootstrap): Verify media",
            "Embed the key",
            "Process the queue",
            "Focus on dyapp-ffi",
        ):
            self.assertEqual(self.errors(subject + TRAILER), "", subject)

    def test_bad_messages(self) -> None:
        cases = {
            "Added a check": "not imperative",
            "Adds a check": "not imperative",
            "Fixing it": "not imperative",
            "add a check": "capital letter",
            "Add a check.": "period",
            "A" * 73: "longer than 72",
            "Close " + ID: "tracker IDs",
        }
        for subject, error in cases.items():
            self.assertIn(error, self.errors(subject + TRAILER), subject)
        self.assertIn("no Co-Authored-By trailer", self.errors("Add a check"))
        self.assertEqual(CHECK.message_errors("Bump x", ALLOWED, True), [])
        self.assertIn(
            "no blank line", self.errors("Add a check\nbody" + TRAILER)
        )

    def test_commit_message_cli(self) -> None:
        Path("build/tmp").mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir="build/tmp") as directory:
            path = Path(directory) / "message"
            for subject, expected in (
                ("test(bootstrap): verify media", 1),
                ("test(bootstrap): Verify media", 0),
            ):
                path.write_text(subject + TRAILER)
                result = subprocess.run(
                    [
                        sys.executable,
                        "-B",
                        str(ROOT / "tests/scripts/check-repository.py"),
                        "--message-file",
                        str(path),
                    ],
                    cwd=ROOT,
                    capture_output=True,
                    text=True,
                )
                self.assertEqual(result.returncode, expected, result.stderr)

    def test_orphans(self) -> None:
        documents = {
            "docs/README.md": "[a](a/README.md)\n[x](https://x)\n",
            "docs/a/README.md": "[b](../b.md#top)\n",
            "docs/b.md": "",
            "docs/c.md": "[b](b.md)\n",
        }
        files = list(documents) + ["docs/img.png", "README.md"]
        self.assertEqual(
            CHECK.orphans(documents, files), ["docs/c.md", "docs/img.png"]
        )

    def test_size_budgets(self) -> None:
        size = {"max_lines": 2, "files": {"big.rs": 3, "gone.rs": 5}}
        texts = {"big.rs": "\n" * 3, "a.py": "\n" * 2, "doc.md": "\n" * 9}
        self.assertEqual(
            CHECK.size_errors(texts, size),
            ["gone.rs: budgeted but not tracked"],
        )
        texts.update({"big.rs": "\n" * 4, "a.py": "\n" * 3})
        self.assertEqual(
            CHECK.size_errors(texts, size),
            [
                "a.py: 3 > 2 lines",
                "big.rs: 4 > 3 lines",
                "gone.rs: budgeted but not tracked",
            ],
        )
        texts = {"big.rs": "\n", "gone.rs": "\n" * 4}
        self.assertEqual(
            CHECK.size_errors(texts, size),
            [
                "big.rs: 1 lines, lower its budget (or drop it)",
                "gone.rs: 4 lines, lower its budget",
            ],
        )

    def test_web_source_size_budgets(self) -> None:
        size = {"max_lines": 2, "files": {"big.css": 3}}
        texts = {
            "big.css": "\n" * 3,
            "page.html": "\n" * 2,
            "style.css": "\n" * 2,
        }
        self.assertEqual(CHECK.size_errors(texts, size), [])
        texts.update(
            {
                "big.css": "\n" * 4,
                "page.html": "\n" * 3,
                "style.css": "\n" * 3,
            }
        )
        self.assertEqual(
            CHECK.size_errors(texts, size),
            [
                "big.css: 4 > 3 lines",
                "page.html: 3 > 2 lines",
                "style.css: 3 > 2 lines",
            ],
        )

    def test_executable_and_script_name_policies(self) -> None:
        allowed = [
            "100755 .beads/hooks/pre-commit",
            "100755 clients/android/gradlew",
            "100644 tests/scripts/check-coverage.py",
            "100644 tests/scripts/desktop-smoke-native.py",
            "100644 tests/scripts/check_untrusted_inputs.py",
            "docs/architecture/client-scenarios.md",
            "",
        ]
        self.assertEqual(CHECK.path_policy_errors(allowed), [])
        rejected = [
            "100755 tools/other.py",
            "100755 tools/example_tool.sh",
            "100644 tools/example_tool.mjs",
            "100644 tests/scripts/check_coverage.py",
            "100644 tests/scripts/desktop_smoke_native.py",
        ]
        errors = CHECK.path_policy_errors(rejected)
        self.assertEqual(len(errors), 6)
        for name in (
            "tools/other.py",
            "tools/example_tool.sh",
            "tools/example_tool.mjs",
            "tests/scripts/check_coverage.py",
            "tests/scripts/desktop_smoke_native.py",
        ):
            self.assertTrue(any(name in error for error in errors), name)

    def test_host_specific_temporary_paths(self) -> None:
        self.assertEqual(
            CHECK.host_path_errors(
                {"tools/example.py": 'root = "build/tmp"\n'}
            ),
            [],
        )
        self.assertEqual(
            CHECK.host_path_errors({"tools/example.py": 'root = "/tmp/ai"\n'}),
            [
                "tools/example.py: host-specific path; use build/ or "
                "agent-neutral instructions"
            ],
        )
        self.assertEqual(
            CHECK.host_path_errors(
                {"docs/agents/project.md": "see ~/.claude or ~/.codex\n"}
            ),
            [
                "docs/agents/project.md: host-specific path; use build/ or "
                "agent-neutral instructions"
            ],
        )
        self.assertEqual(
            CHECK.host_path_errors(
                {"tests/scripts/rust-check.sh": "mkdir -p /tmp/ai\n"}
            ),
            [],
        )

    def test_source_debt_markers(self) -> None:
        texts = {
            "a.rs": "// TO"
            "DO: later\n// FIX"
            "ME: now\n// pony"
            "tail: plugin debt\n// shortcut: bounded queue, "
            "replace with paging\n",
        }
        errors = CHECK.debt_errors(texts)
        self.assertEqual(len(errors), 3)
        self.assertTrue(all("a.rs:" in error for error in errors))


if __name__ == "__main__":
    unittest.main()
