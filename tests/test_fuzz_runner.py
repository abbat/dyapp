"""Check fuzz build selection and limits without compiling fuzz binaries."""

import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TARGETS = [
    "node",
    "sticker_webp",
    "keypackage",
    "client_replies",
    "deny_reply",
    "media_reply",
    "profile_link",
    "safety_qr",
]
CARGO = """#!/usr/bin/env python3
import json, os, sys
from pathlib import Path
root = Path(__file__).resolve().parents[1]
with (root / "calls.jsonl").open("a") as stream:
    stream.write(json.dumps(["cargo", *sys.argv[1:]]) + "\\n")
if sys.argv[1:3] == ["fuzz", "list"]:
    if os.environ.get("FAIL_LIST"):
        sys.exit(43)
    if os.environ.get("EMPTY_LIST"):
        sys.exit(0)
    print(
        "node\\nsticker_webp\\nkeypackage\\nclient_replies"
        "\\ndeny_reply\\nmedia_reply\\nprofile_link\\nsafety_qr"
    )
elif sys.argv[1:3] == ["fuzz", "build"]:
    selected = [
        arg
        for arg in sys.argv[3:]
        if arg in (
            "node",
            "sticker_webp",
            "keypackage",
            "client_replies",
            "deny_reply",
            "media_reply",
            "profile_link",
            "safety_qr",
        )
    ]
    selected = selected or [
        "node",
        "sticker_webp",
        "keypackage",
        "client_replies",
        "deny_reply",
        "media_reply",
        "profile_link",
        "safety_qr",
    ]
    if os.environ.get("FAIL_TARGET") in selected:
        sys.exit(42)
    for target in selected:
        binary = root / "build/fuzz/fixture-host/release" / target
        binary.parent.mkdir(parents=True, exist_ok=True)
        binary.write_text(%s)
        binary.chmod(0o755)
"""
BINARY = """#!/usr/bin/env python3
import json, os, sys
from pathlib import Path
root = Path(__file__).resolve().parents[4]
with (root / "calls.jsonl").open("a") as stream:
    stream.write(json.dumps(
        ["run", Path(sys.argv[0]).name, *sys.argv[1:]]) + "\\n")
failure = os.environ.get("FAIL_RUN")
if failure == "incomplete":
    sys.exit(0)
if failure:
    print(f"synthetic {failure}")
    sys.exit(1)
print("Done 1 runs in 1 second(s)")
"""


class FuzzRunner(unittest.TestCase):
    def run_stage(
        self,
        selected: "str | None" = None,
        fail: "str | None" = None,
        fail_list: bool = False,
        empty_list: bool = False,
        fail_run: "str | None" = None,
    ) -> "tuple[subprocess.CompletedProcess[str], list[list[str]]]":
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=build) as directory:
            root = Path(directory)
            script = root / "tests/scripts/rust-check.sh"
            script.parent.mkdir(parents=True)
            shutil.copyfile(ROOT / "tests/scripts/rust-check.sh", script)
            (root / "tests/fuzz").mkdir()
            tools = root / "bin"
            tools.mkdir()
            for name, source in {
                "cargo": CARGO % repr(BINARY),
                "rustc": "#!/bin/sh\nprintf 'host: fixture-host\\n'\n",
            }.items():
                path = tools / name
                path.write_text(source)
                path.chmod(0o755)
            env = dict(
                os.environ,
                PATH=f"{tools}:{os.environ['PATH']}",
                FUZZ_SECONDS="1",
            )
            env.pop("FUZZ_TARGETS", None)
            env.pop("FAIL_TARGET", None)
            env.pop("FAIL_LIST", None)
            env.pop("EMPTY_LIST", None)
            env.pop("FAIL_RUN", None)
            if fail_run is not None:
                env["FAIL_RUN"] = fail_run
            if fail_list:
                env["FAIL_LIST"] = "1"
            if empty_list:
                env["EMPTY_LIST"] = "1"
            if selected is not None:
                env["FUZZ_TARGETS"] = selected
            if fail:
                env["FAIL_TARGET"] = fail
            result = subprocess.run(
                ["bash", str(script), "--raw", "fuzz"],
                env=env,
                capture_output=True,
                text=True,
                check=False,
            )
            log = root / "calls.jsonl"
            lines = log.read_text().splitlines() if log.exists() else []
            calls = [json.loads(line) for line in lines]
            return result, calls

    def test_default_and_selected_builds_preserve_limits(self) -> None:
        for selected in [
            None,
            "sticker_webp",
            "keypackage",
            "client_replies deny_reply media_reply",
            "profile_link safety_qr",
            "node sticker_webp",
            "sticker_webp node",
        ]:
            with self.subTest(selected=selected):
                result, calls = self.run_stage(selected)
                self.assertEqual(result.returncode, 0, result.stderr)
                builds = [
                    row for row in calls if row[1:3] == ["fuzz", "build"]
                ]
                requested = selected.split() if selected else TARGETS
                if selected:
                    self.assertEqual([row[-1] for row in builds], requested)
                else:
                    self.assertEqual(len(builds), 1)
                    self.assertFalse(set(builds[0]) & set(TARGETS))
                runs = [row for row in calls if row[0] == "run"]
                self.assertEqual([row[1] for row in runs], requested)
                for row in runs:
                    self.assertIn("-max_total_time=1", row)
                    self.assertIn("-rss_limit_mb=4096", row)
                    self.assertEqual(
                        "-max_len=262144" in row, row[1] == "sticker_webp"
                    )
                    self.assertEqual(
                        "-max_len=20480" in row, row[1] == "keypackage"
                    )
                    self.assertEqual(
                        "-max_len=4096" in row, row[1] == "profile_link"
                    )
                    self.assertEqual(
                        "-max_len=589829" in row, row[1] == "safety_qr"
                    )
                    self.assertEqual(
                        "-max_len=1089536" in row,
                        row[1]
                        in {"client_replies", "deny_reply", "media_reply"},
                    )
                    self.assertTrue(
                        any(
                            arg.endswith(f"/{row[1]}/")
                            for arg in row
                            if arg.startswith("-artifact_prefix=")
                        )
                    )

    def test_discovery_failure_or_empty_selection_cannot_pass(self) -> None:
        for selected, fail, empty, status in [
            (None, True, False, 43),
            (None, False, True, 2),
            ("  ", False, False, 2),
        ]:
            with self.subTest(selected=selected, fail=fail, empty=empty):
                result, calls = self.run_stage(
                    selected, fail_list=fail, empty_list=empty
                )
                self.assertEqual(result.returncode, status, result.stderr)
                self.assertFalse(any(row[0] == "run" for row in calls))

    def test_selected_build_failure_stops_before_execution(self) -> None:
        result, calls = self.run_stage("sticker_webp", fail="sticker_webp")
        self.assertEqual(result.returncode, 42)
        self.assertFalse(any(row[0] == "run" for row in calls))

    def test_panic_oom_and_incomplete_output_cannot_pass(self) -> None:
        for failure in ["panic", "oom", "incomplete"]:
            with self.subTest(failure=failure):
                result, calls = self.run_stage("node", fail_run=failure)
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(
                    len([row for row in calls if row[0] == "run"]), 1
                )


if __name__ == "__main__":
    unittest.main()
