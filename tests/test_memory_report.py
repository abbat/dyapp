"""Observe the harness saving every node before a real gate failure."""

import hashlib
import importlib.util
import io
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tests/scripts"))
# This test imports the report helper from the path added above.
from memory_heap import (  # noqa: E402 -- path set above
    PROFILE,
    RECORD,
    daemon_command,
    live_bytes,
)
from memory_report import write_report  # noqa: E402 -- path set above

SPEC = importlib.util.spec_from_file_location(
    "network_memory", ROOT / "tests/scripts/network-test.py"
)
assert SPEC is not None and SPEC.loader is not None, (
    "Python source loader is unavailable"
)
NETWORK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(NETWORK)


class MemoryReports(unittest.TestCase):
    def test_complete_success_and_failure_keep_all_node_samples(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "dyappd").write_bytes(b"measured release binary")
            expected = hashlib.sha256(b"measured release binary").hexdigest()

            def start(
                _bin: "str",
                _storage: "str | Path",
                peers: "list[tuple[str, str]]",
                processes: "list[object]",
                environments: "list[dict[str, str]]",
                flood: "bool",
            ) -> None:
                self.assertFalse(flood)
                peers.extend([("tcp", "quic")] * 3)
                processes.extend([object()] * 3)
                for port in (7071, 7072, 7073):
                    environments.append({"DYAPPD_STORAGE_DIR": str(port)})

            for peaks, failure, profiled in [
                ([110, 109, 100], False, False),
                ([110, 111, 112], True, False),
                ([110, 111, 112], False, True),
            ]:
                environment = {"DYAPP_MEMORY_REPORT_DIR": str(root)}
                if profiled:
                    environment[PROFILE] = "/fixture/libmemusage.so"
                with (
                    patch.object(NETWORK, "start", side_effect=start),
                    patch.object(NETWORK, "stop") as stop,
                    patch.object(NETWORK, "mailbox"),
                    patch.object(NETWORK, "media"),
                    patch.object(NETWORK, "PLATEAU_SECONDS", 2),
                    patch.object(
                        NETWORK.time,
                        "monotonic",
                        side_effect=[0, 0, 1, 1, 2, 2, 3],
                    ),
                    patch.object(
                        NETWORK, "rss", side_effect=[100, 100, 100] + peaks
                    ),
                    patch.object(NETWORK, "live_bytes", return_value=4096),
                    patch.dict(os.environ, environment, clear=True),
                    patch("sys.stdout", io.StringIO()),
                ):
                    if failure:
                        with self.assertRaisesRegex(
                            RuntimeError, r"Nodes \[2, 3\]"
                        ):
                            NETWORK.plateau(str(root))
                    else:
                        NETWORK.plateau(str(root))
                    self.assertEqual(stop.call_args.args[1], failure)
            paths = list(root.glob("memory-plateau-*.json"))
            self.assertEqual(len(paths), 3)
            reports = [json.loads(path.read_text()) for path in paths]
            self.assertEqual(
                sorted(len(r["failed_nodes"]) for r in reports), [0, 2, 2]
            )
            heap = [
                sample["live_glibc_bytes"]
                for report in reports
                for sample in report["samples"]
                if "live_glibc_bytes" in sample
            ]
            self.assertEqual(heap, [[4096] * 3, [4096] * 3])
            for report in reports:
                self.assertEqual(report["binary_sha256"], expected)
                self.assertEqual(report["growth_limit"], 0.10)
                self.assertEqual(len(report["nodes"]), 3)
                self.assertEqual(report["rounds"], 2)
                self.assertEqual(report["samples"][1]["elapsed_seconds"], 2)
                self.assertEqual(report["measured_seconds"], 3)

    def test_heap_sample_ignores_headers_and_a_partial_write(self) -> None:
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=build) as directory:
            trace = Path(directory) / "glibc-heap.bin"
            header = RECORD.pack(0, 0, 5)
            trace.write_bytes(header * 2)
            with self.assertRaisesRegex(ValueError, "heap trace"):
                live_bytes(trace)
            trace.write_bytes(
                header * 2
                + RECORD.pack(18_000, 30, 42)
                + RECORD.pack(16_000, 40, 35)
                + RECORD.pack(99_000, 0, 52)[:12]
            )
            self.assertEqual(live_bytes(trace), 18_000)

    def test_profile_preloads_only_the_measured_daemon(self) -> None:
        binary = "/fixture/dyappd"
        self.assertEqual(daemon_command(binary, {}), [binary])
        command = daemon_command(
            binary,
            {
                PROFILE: "/fixture/libmemusage.so",
                "DYAPPD_STORAGE_DIR": "/fixture/node",
            },
        )
        self.assertEqual(command[-1], binary)
        self.assertIn("LD_PRELOAD=/fixture/libmemusage.so", command)
        self.assertIn("MEMUSAGE_OUTPUT=/fixture/node/glibc-heap.bin", command)
        self.assertIn("--fsize=536870912:536870912", command)

    def test_incomplete_observation_cannot_create_success_report(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            with self.assertRaisesRegex(RuntimeError, "Incomplete"):
                write_report([], 1, 300, 0.10, "/missing", directory)
            with self.assertRaisesRegex(RuntimeError, "Too few"):
                write_report([], 300, 300, 0.10, "/missing", directory)
            self.assertFalse(list(Path(directory).glob("*.json")))


if __name__ == "__main__":
    unittest.main()
