"""Separate completed native archives from remote shell diagnostics."""

import base64
import io
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tarfile
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "tests/scripts/android-visual-collect.sh"
SAFETY = ROOT / "tests/scripts/android_safety_evidence.py"
PNG = base64.b64decode(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8"
    "AAwMCAO+a0uUAAAAASUVORK5CYII="
)
ADB = """#!/usr/bin/env python3
import hashlib
import json
import os
from pathlib import Path
import sys
args = sys.argv[1:]
with open(os.environ["COMMAND_LOG"], "a") as log:
    log.write(json.dumps(args) + "\\n")
mode = os.environ["EXPORT_MODE"]
if args[2:7] == ["shell", "-T", "run-as", "com.dyapp", "cat"]:
    if mode == "safety-mixed" and args[-1].endswith("foreign-ru.png"):
        print("frame did not complete", file=sys.stderr)
        sys.exit(1)
    sys.stdout.buffer.write(Path(os.environ["PAYLOAD"]).read_bytes())
    if mode == "safety-mixed" and args[-1].endswith("matched-ru.png"):
        sys.stdout.buffer.write(b"unexpected raw output")
elif args[2:6] == ["shell", "run-as", "com.dyapp", "sha256sum"]:
    if mode == "invalid-digest":
        print("not a checksum")
    else:
        digest = hashlib.sha256(Path(os.environ["PAYLOAD"]).read_bytes())
        print(digest.hexdigest() + "  " + args[6])
elif args[2:5] == ["shell", "run-as", "com.dyapp"]:
    assert args[5] == "tar" and args[6] == "-cf"
    if mode == "missing":
        print("capture directory is absent", file=sys.stderr)
        sys.exit(1)
    if mode == "denied":
        print("remote archive creation denied", file=sys.stderr)
        sys.exit(13)
    print("remote shell stdout diagnostic")
    print("remote shell stderr diagnostic", file=sys.stderr)
elif args[2:5] == ["exec-out", "run-as", "com.dyapp"]:
    assert args[5] == "cat"
    if mode == "broken-transfer":
        sys.stdout.buffer.write(b"truncated transfer")
        print("binary transfer failed", file=sys.stderr)
        sys.exit(17)
    sys.stdout.buffer.write(Path(os.environ["PAYLOAD"]).read_bytes())
    if mode == "silent-corruption":
        sys.stdout.buffer.write(b"remote cat diagnostic after complete tar")
else:
    raise AssertionError(args)
"""


class AndroidVisualCollection(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory(dir=ROOT / "build")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.report = self.root / "reports with spaces"
        self.report.mkdir()
        self.adb = self.root / "adb"
        self.adb.write_text(ADB)
        self.adb.chmod(0o755)
        self.commands = self.root / "commands.jsonl"
        self.payload = self.root / "payload.tar"
        with tarfile.open(self.payload, "w") as archive:
            body = b'{"partial": true}'
            member = tarfile.TarInfo(
                "files/owner-approval-visual/manifest.json"
            )
            member.size = len(body)
            archive.addfile(member, io.BytesIO(body))

    def run_export(
        self,
        mode: str,
        directory: str = "files/owner-approval-visual",
        name: str = "native",
    ) -> subprocess.CompletedProcess[str]:
        return self.run_adb_fixture(
            ["bash", str(SCRIPT), str(self.report), directory, name],
            mode,
            self.payload,
        )

    def run_adb_fixture(
        self, command: list[str], mode: str, payload: Path
    ) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            command,
            env={
                **os.environ,
                "PATH": str(self.root) + os.pathsep + os.environ["PATH"],
                "COMMAND_LOG": str(self.commands),
                "PAYLOAD": str(payload),
                "EXPORT_MODE": mode,
            },
            capture_output=True,
            text=True,
            timeout=10,
            check=False,
        )

    def calls(self) -> list[list[str]]:
        return [
            json.loads(line) for line in self.commands.read_text().splitlines()
        ]

    def run_safety_export(
        self, mode: str, status: int
    ) -> subprocess.CompletedProcess[str]:
        frame = self.root / "frame.png"
        frame.write_bytes(PNG)
        return self.run_adb_fixture(
            [sys.executable, "-B", str(SAFETY), str(self.report), str(status)],
            mode,
            frame,
        )

    def test_successful_safety_collection_keeps_all_six_images(self) -> None:
        result = self.run_safety_export("success", 0)
        self.assertEqual(result.returncode, 0, result.stderr)
        images = sorted(self.report.glob("contact-safety-*.png"))
        self.assertEqual(len(images), 6)
        self.assertEqual(len(self.calls()), 6)
        self.assertTrue(all(path.read_bytes() == PNG for path in images))

    def test_partial_safety_collection_preserves_primary_failure(self) -> None:
        for original, expected in ((17, 17), (0, 1)):
            with self.subTest(original=original):
                result = self.run_safety_export("safety-mixed", original)
                self.assertEqual(result.returncode, expected, result.stderr)
                self.assertIn("foreign-ru.png", result.stderr)
                self.assertIn("matched-ru.png", result.stderr)
                images = sorted(self.report.glob("contact-safety-*.png"))
                self.assertEqual(len(images), 4)
                self.assertFalse(
                    (self.report / "contact-safety-foreign-ru.png").exists()
                )
                self.assertFalse(
                    (self.report / "contact-safety-matched-ru.png").exists()
                )
                for path in images:
                    self.assertEqual(path.read_bytes(), PNG, path.name)

    def test_remote_diagnostics_cannot_contaminate_completed_archive(
        self,
    ) -> None:
        result = self.run_export("success")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(
            (self.report / "native.tar").read_bytes(),
            self.payload.read_bytes(),
        )
        diagnostics = (self.report / "native-collection-error.txt").read_text()
        self.assertIn("stdout diagnostic", diagnostics)
        self.assertIn("stderr diagnostic", diagnostics)
        self.assertEqual(
            [call[2] for call in self.calls()], ["shell", "shell", "exec-out"]
        )
        self.assertEqual(self.calls()[0][-2], self.calls()[1][-1])
        self.assertEqual(self.calls()[0][-2], self.calls()[2][-1])

    def test_comparison_phase_uses_the_same_verified_transfer(self) -> None:
        result = self.run_export(
            "success", "files/comparison-visual", "comparison"
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(
            (self.report / "comparison.tar").read_bytes(),
            self.payload.read_bytes(),
        )
        self.assertEqual(self.calls()[0][-1], "files/comparison-visual")
        self.assertEqual(
            self.calls()[0][-2], "files/native-visual-export-comparison.tar"
        )

    def test_received_view_phase_uses_the_same_verified_transfer(self) -> None:
        result = self.run_export(
            "success", "files/received-views-visual", "views"
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(
            (self.report / "views.tar").read_bytes(), self.payload.read_bytes()
        )
        self.assertEqual(self.calls()[0][-1], "files/received-views-visual")
        self.assertEqual(
            self.calls()[0][-2], "files/native-visual-export-views.tar"
        )

    def test_update_phase_uses_the_same_verified_transfer(self) -> None:
        result = self.run_export(
            "success", "files/update-notice-visual", "updates"
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(
            (self.report / "updates.tar").read_bytes(),
            self.payload.read_bytes(),
        )
        self.assertEqual(self.calls()[0][-1], "files/update-notice-visual")
        self.assertEqual(
            self.calls()[0][-2], "files/native-visual-export-updates.tar"
        )

    def test_activity_phase_uses_the_same_verified_transfer(self) -> None:
        result = self.run_export(
            "success", "files/activity-visual", "activity"
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(
            (self.report / "activity.tar").read_bytes(),
            self.payload.read_bytes(),
        )
        self.assertEqual(self.calls()[0][-1], "files/activity-visual")
        self.assertEqual(
            self.calls()[0][-2], "files/native-visual-export-activity.tar"
        )

    def test_every_capture_phase_reaches_the_verified_collector(self) -> None:
        capture = (
            ROOT / "tests/scripts/android-visual-capture.sh"
        ).read_text()
        phases = set(re.findall(r"([a-z][a-z-]*):(files/[a-z-]+)", capture))
        self.assertIn(("recovery", "files/search-recovery-visual"), phases)
        self.assertIn(("profile-share", "files/profile-share-visual"), phases)
        for name, directory in sorted(phases):
            with self.subTest(name=name):
                before = len(self.calls()) if self.commands.exists() else 0
                result = self.run_export("success", directory, name)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(
                    (self.report / f"{name}.tar").read_bytes(),
                    self.payload.read_bytes(),
                )
                calls = self.calls()[before:]
                self.assertEqual(len(calls), 3)
                self.assertEqual(calls[0][-1], directory)
                remote = f"files/native-visual-export-{name}.tar"
                self.assertEqual(calls[0][-2], remote)
                self.assertEqual(calls[1][-1], remote)
                self.assertEqual(calls[2][-1], remote)

    def test_unentered_phase_has_diagnostics_instead_of_a_fake_archive(
        self,
    ) -> None:
        result = self.run_export("missing")
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse((self.report / "native.tar").exists())
        self.assertIn(
            "capture directory is absent",
            (self.report / "native-collection-error.txt").read_text(),
        )
        self.assertEqual(len(self.calls()), 1)

    def test_creation_failure_does_not_start_transfer(self) -> None:
        result = self.run_export("denied")
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse((self.report / "native.tar").exists())
        self.assertEqual(len(self.calls()), 1)

    def test_real_transfer_failure_stays_nonzero_with_partial_evidence(
        self,
    ) -> None:
        result = self.run_export("broken-transfer")
        self.assertEqual(result.returncode, 17)
        archive = self.report / "native.tar"
        self.assertEqual(archive.read_bytes(), b"truncated transfer")
        with self.assertRaises(tarfile.ReadError):
            with tarfile.open(archive):
                self.fail("corrupt transfer unexpectedly opened")
        self.assertIn(
            "binary transfer failed",
            (self.report / "native-collection-error.txt").read_text(),
        )

    def test_successful_adb_status_cannot_accept_extra_transfer_bytes(
        self,
    ) -> None:
        result = self.run_export("silent-corruption")
        with tarfile.open(self.report / "native.tar") as archive:
            self.assertEqual(len(archive.getnames()), 1)
        self.assertNotEqual(result.returncode, 0)

    def test_unverifiable_remote_digest_never_starts_binary_transfer(
        self,
    ) -> None:
        result = self.run_export("invalid-digest")
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse((self.report / "native.tar").exists())
        self.assertEqual(
            [call[2] for call in self.calls()], ["shell", "shell"]
        )

    def test_invalid_paths_never_reach_adb(self) -> None:
        for directory, name in (
            ("../outside", "native"),
            ("files/capture;command", "native"),
            ("files/owner-approval-visual", "../outside"),
        ):
            with self.subTest(directory=directory, name=name):
                result = self.run_export("success", directory, name)
                self.assertNotEqual(result.returncode, 0)
                self.assertFalse(self.commands.exists())


if __name__ == "__main__":
    unittest.main()
