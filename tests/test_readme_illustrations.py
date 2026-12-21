"""Reject incomplete or substituted README release illustrations."""

from base64 import b64decode
import hashlib
import importlib.util
import json
from pathlib import Path
import tempfile
from unittest import TestCase

WEBP = b64decode(
    "UklGRjoAAABXRUJQVlA4IC4AAACQAQCdASoEAAQAAUAmJaACdLoAA5gA"
    "/vtV4/+lwf/S4P/pcH/pcH8bss4bpAAA"
)
PNG = b64decode(
    "iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAIAAAAmkwkpAAAAFElEQVR4"
    "nGNkYPjPAANMDEgANwcAMdMBB1sLEtoAAAAASUVORK5CYII="
)

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "compose_readme_captures",
    ROOT / "tools/scripts/compose-readme-captures.py",
)
assert SPEC is not None and SPEC.loader is not None
COMPOSER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(COMPOSER)
SOURCE = "1" * 40


class ReadmeIllustrations(TestCase):
    def setUp(self) -> None:
        scratch = ROOT / "build" / "tmp"
        scratch.mkdir(parents=True, exist_ok=True)
        directory = tempfile.TemporaryDirectory(dir=scratch)
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.manifest = self.root / "manifest.json"
        records = {}
        for language in ("en", "ru"):
            for desktop, android in (
                ("search", "matched-profile"),
                ("chat", "chat"),
            ):
                target = self.root / f"{desktop}-{language}.webp"
                target.write_bytes(WEBP)
                records[target.name] = {
                    "desktop": f"readme-{desktop}-{language}-1280.png",
                    "android": f"{android}-{language}-412-light-100-top.png",
                    "sha256": hashlib.sha256(target.read_bytes()).hexdigest(),
                }
        self.records = records
        self.save_manifest()

    def save_manifest(self) -> None:
        self.manifest.write_text(
            json.dumps({"source_sha": SOURCE, "illustrations": self.records})
        )

    def test_exact_release_bundle_and_source(self) -> None:
        COMPOSER.verify_illustrations(SOURCE, self.root)
        with self.assertRaisesRegex(ValueError, "requested source"):
            COMPOSER.verify_illustrations("2" * 40, self.root)

    def test_inventory_rejects_missing_and_extra_files(self) -> None:
        (self.root / "chat-ru.webp").rename(self.root / "bonus.webp")
        with self.assertRaisesRegex(ValueError, "inventory"):
            COMPOSER.verify_illustrations(SOURCE, self.root)

    def test_rejects_substituted_bytes_and_wrong_media_type(self) -> None:
        target = self.root / "search-en.webp"
        target.write_bytes(PNG)
        with self.assertRaisesRegex(ValueError, "differs from"):
            COMPOSER.verify_illustrations(SOURCE, self.root)
        self.records[target.name]["sha256"] = hashlib.sha256(
            target.read_bytes()
        ).hexdigest()
        self.save_manifest()
        with self.assertRaisesRegex(ValueError, "Invalid WebP container"):
            COMPOSER.verify_illustrations(SOURCE, self.root)

    def test_rejects_mismatched_locale_in_manifest(self) -> None:
        self.records["chat-en.webp"]["desktop"] = "readme-chat-ru-1280.png"
        self.save_manifest()
        with self.assertRaisesRegex(ValueError, "differs from"):
            COMPOSER.verify_illustrations(SOURCE, self.root)
