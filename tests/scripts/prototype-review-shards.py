"""Merge disjoint reports from independent Desktop capture processes."""

import argparse
import json
from pathlib import Path
import shutil


def merge(shards: list[Path], output: Path) -> None:
    inventory: list[str] | None = None
    criteria: dict[str, object] = {}
    layout: dict[str, object] = {}
    images: dict[str, Path] = {}
    for shard in shards:
        report = json.loads((shard / "criteria.json").read_text())
        full = report["all_shots"]
        selected = set(report["expected"])
        measures = json.loads((shard / "layout.json").read_text())
        shots = report["shots"]
        files = {path.stem: path for path in shard.glob("*.png")}
        if inventory is None:
            inventory = full
        if full != inventory or len(set(full)) != len(full):
            raise ValueError(f"Inconsistent full inventory in {shard}")
        duplicates = len(selected) != len(report["expected"])
        if duplicates or selected & criteria.keys():
            raise ValueError(f"Duplicate capture entries in {shard}")
        measured = {
            name
            for name in selected
            if "--" not in name
            and name.endswith(("-en-440", "-ru-440", "-en-1280", "-ru-1280"))
        }
        if (
            not selected
            or selected != shots.keys()
            or measured != measures.keys()
            or selected != files.keys()
            or any(path.stat().st_size == 0 for path in files.values())
        ):
            raise ValueError(f"Incomplete capture shard {shard}")
        criteria.update(shots)
        layout.update(measures)
        images.update(files)

    if inventory is None or criteria.keys() != set(inventory):
        raise ValueError("Combined capture does not match the full inventory")

    output.mkdir(parents=True, exist_ok=False)
    for path in images.values():
        shutil.copyfile(path, output / path.name)
    (output / "layout.json").write_text(json.dumps(layout))
    (output / "criteria.json").write_text(
        json.dumps(
            {"shots": criteria, "expected": inventory, "all_shots": inventory}
        )
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("shards", type=Path, nargs="+")
    args = parser.parse_args()
    merge(args.shards, args.output)


if __name__ == "__main__":
    main()
