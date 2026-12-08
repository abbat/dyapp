"""Compare native release builds and report changed ZIP members."""

import argparse
import hashlib
import json
import zipfile
from pathlib import Path


def digest(path: Path) -> str:
    with path.open("rb") as stream:
        if not stream.read(1):
            raise ValueError(f"Empty release artifact: {path}")
        stream.seek(0)
        return hashlib.file_digest(stream, "sha256").hexdigest()


def members(path: Path) -> dict[str, str]:
    with zipfile.ZipFile(path) as archive:
        result = {}
        for name in archive.namelist():
            with archive.open(name) as stream:
                checksum = hashlib.sha256()
                for chunk in iter(lambda: stream.read(1024 * 1024), b""):
                    checksum.update(chunk)
                result[name] = checksum.hexdigest()
    return result


def compare(first: Path, second: Path) -> dict[str, object]:
    hashes = [digest(first), digest(second)]
    result: dict[str, object] = {
        "sha256": hashes,
        "identical": hashes[0] == hashes[1],
    }
    if first.suffix in {".ipa", ".zip"} and not result["identical"]:
        left, right = members(first), members(second)
        result["changed_members"] = {
            name: [left.get(name), right.get(name)]
            for name in sorted(left.keys() | right.keys())
            if left.get(name) != right.get(name)
        }
    return result


FILES = {
    "ios": ("DYApp-unsigned.ipa", "libdyapp_ffi.a"),
    "macos": ("DYApp-unsigned.zip",),
    "windows": ("portable.zip", "dyapp-windows.exe"),
}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("platform", choices=FILES)
    parser.add_argument("artifacts", type=Path)
    args = parser.parse_args()
    files = FILES[args.platform]
    first, second = (
        args.artifacts / f"reproducible-{args.platform}-{replica}"
        for replica in (1, 2)
    )
    missing = [
        f"{replica.name}/{name}"
        for replica in (first, second)
        for name in files
        if not (replica / name).is_file()
    ]
    if missing:
        print(
            json.dumps(
                {
                    "error": "Native release inputs are missing",
                    "missing": missing,
                }
            )
        )
        return 1
    try:
        report = {name: compare(first / name, second / name) for name in files}
    except (OSError, ValueError, zipfile.BadZipFile) as error:
        print(json.dumps({"error": str(error)}))
        return 1
    print(json.dumps(report, indent=2))
    return 0 if all(value["identical"] for value in report.values()) else 1


if __name__ == "__main__":
    raise SystemExit(main())
