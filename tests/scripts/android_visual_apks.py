"""Verify the exact Actions archive and stage only visual-test APKs."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import stat
import zipfile

APKS = (
    "android/lifecycle/app-base.apk",
    "android/app/outputs/apk/androidTest/debug/app-debug-androidTest.apk",
)


def stage(
    archive_path: Path, packages: Path, producer: dict[str, str]
) -> dict[str, object]:
    for key, pattern in (
        ("source_sha", r"[0-9a-f]{40}"),
        ("producer_run", r"[1-9][0-9]{0,19}"),
        ("artifact_id", r"[1-9][0-9]{0,19}"),
        ("artifact_digest", r"sha256:[0-9a-f]{64}"),
    ):
        if re.fullmatch(pattern, producer.get(key, "")) is None:
            raise ValueError(f"Invalid visual producer {key}")

    apk_sha256: dict[str, str] = {}
    with archive_path.open("rb") as stream:
        actual = "sha256:" + hashlib.file_digest(stream, "sha256").hexdigest()
        if actual != producer["artifact_digest"]:
            raise ValueError("Android visual artifact digest mismatch")
        stream.seek(0)
        with zipfile.ZipFile(stream) as archive:
            names = archive.namelist()
            if len(names) != len(set(names)):
                raise ValueError("Duplicate Android visual artifact members")
            if not set(APKS).issubset(names):
                raise ValueError("Android visual artifact is missing an APK")
            packages.mkdir()
            for name in APKS:
                member = archive.getinfo(name)
                mode = stat.S_IFMT(member.external_attr >> 16)
                if member.file_size == 0 or mode not in (0, stat.S_IFREG):
                    raise ValueError(
                        f"Invalid Android visual APK member: {name}"
                    )
                path = packages / name
                path.parent.mkdir(parents=True, exist_ok=True)
                with archive.open(member) as source, path.open("xb") as target:
                    shutil.copyfileobj(source, target)
                with path.open("rb") as apk:
                    digest = hashlib.file_digest(apk, "sha256")
                    apk_sha256[name] = digest.hexdigest()

    return {**producer, "apk_sha256": apk_sha256}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", required=True, type=Path)
    parser.add_argument("--packages", required=True, type=Path)
    parser.add_argument("--source", required=True)
    parser.add_argument("--run", required=True)
    parser.add_argument("--artifact-id", required=True)
    parser.add_argument("--digest", required=True)
    parser.add_argument("--receipt", required=True, type=Path)
    args = parser.parse_args()
    producer = {
        "source_sha": args.source,
        "producer_run": args.run,
        "artifact_id": args.artifact_id,
        "artifact_digest": args.digest,
    }
    try:
        receipt = stage(args.archive, args.packages, producer)
        args.receipt.write_text(json.dumps(receipt, indent=2) + "\n")
    except (OSError, ValueError, RuntimeError, zipfile.BadZipFile) as error:
        parser.exit(1, f"Android visual artifact rejected: {error}\n")


if __name__ == "__main__":
    main()
