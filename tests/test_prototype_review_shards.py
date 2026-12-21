"""Require the complete prototype inventory from independent processes."""

import importlib.util
import json
from pathlib import Path
import tempfile
from unittest import TestCase

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "prototype_review_shards",
    ROOT / "tests/scripts/prototype-review-shards.py",
)
assert SPEC is not None and SPEC.loader is not None
MERGER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MERGER)

SHOTS = ["profile-en-440", "profile-ru-440"]


class PrototypeReviewShards(TestCase):
    def setUp(self) -> None:
        scratch = ROOT / "build" / "tmp"
        scratch.mkdir(parents=True, exist_ok=True)
        directory = tempfile.TemporaryDirectory(dir=scratch)
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)

    def shard(self, name: str, shot: str) -> Path:
        root = self.root / name
        root.mkdir()
        (root / f"{shot}.png").write_bytes(b"fixture")
        (root / "layout.json").write_text(json.dumps({shot: []}))
        (root / "criteria.json").write_text(
            json.dumps(
                {
                    "all_shots": SHOTS,
                    "expected": [shot],
                    "shots": {shot: ["retained finding"]},
                }
            )
        )
        return root

    def test_merge_requires_the_full_disjoint_inventory(self) -> None:
        english = self.shard("english", SHOTS[0])
        russian = self.shard("russian", SHOTS[1])
        output = self.root / "combined"
        with self.assertRaisesRegex(ValueError, "full inventory"):
            MERGER.merge([english], output)
        with self.assertRaisesRegex(ValueError, "Duplicate"):
            MERGER.merge([english, english], output)
        self.assertFalse(output.exists())
        MERGER.merge([english, russian], output)
        report = json.loads((output / "criteria.json").read_text())
        self.assertEqual(report["expected"], SHOTS)
        self.assertEqual(report["shots"][SHOTS[1]], ["retained finding"])

    def test_missing_image_rejects_an_individual_shard(self) -> None:
        english = self.shard("english", SHOTS[0])
        (english / f"{SHOTS[0]}.png").write_bytes(b"")
        with self.assertRaisesRegex(ValueError, "Incomplete capture shard"):
            MERGER.merge([english], self.root / "combined")
