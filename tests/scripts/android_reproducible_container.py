"""Build an Android release from fresh source and output trees."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess


def prepare(
    source: Path, workspace: Path, cache: Path, epoch: str
) -> dict[str, str]:
    if workspace.exists():
        raise ValueError("Reproducible workspace must start absent")
    workspace.parent.mkdir(parents=True, exist_ok=True)
    shutil.copytree(source, workspace, symlinks=True)
    if (workspace / "build").exists() or (
        workspace / "clients/android/.gradle"
    ).exists():
        raise ValueError("Committed snapshot contains cached project outputs")
    target = workspace / "build"
    home = target / "gradle-home"
    (home / "caches").mkdir(parents=True)
    for destination, original in (
        (home / "wrapper", cache / "wrapper"),
        (home / "caches/modules-2", cache / "caches/modules-2"),
    ):
        if not original.is_dir():
            raise ValueError(
                f"Prepared dependency cache is absent: {original}"
            )
        destination.symlink_to(original, target_is_directory=True)
    temporary = target / "tmp"
    temporary.mkdir()
    environment = os.environ.copy()
    environment.update(
        {
            "SOURCE_DATE_EPOCH": epoch,
            "GRADLE_USER_HOME": str(home),
            "DYAPP_ANDROID_FRESH": "1",
            "TMPDIR": str(temporary),
            "JAVA_TOOL_OPTIONS": os.environ.get("JAVA_TOOL_OPTIONS", "")
            + f" -Djava.io.tmpdir={temporary}",
        }
    )
    return environment


def retain_jni_evidence(workspace: Path, reports: Path) -> None:
    maps = reports / "jni-diagnostics"
    hashes: dict[str, str] = {}
    for abi, target in (
        ("arm64-v8a", "aarch64-linux-android"),
        ("x86_64", "x86_64-linux-android"),
    ):
        map_file = maps / f"{target}.map"
        if map_file.stat().st_size == 0:
            raise ValueError(f"Empty linker map: {map_file}")
        staged = (
            workspace
            / "build/android/app/rust/release/jniLibs"
            / abi
            / "libdyapp_ffi.so"
        )
        with staged.open("rb") as stream:
            hashes[abi] = hashlib.file_digest(stream, "sha256").hexdigest()
    (maps / "jni-before-packaging.json").write_text(
        json.dumps(hashes, indent=2) + "\n", encoding="utf-8"
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", required=True, type=Path)
    parser.add_argument("--workspace", required=True, type=Path)
    parser.add_argument("--reports", required=True, type=Path)
    parser.add_argument("--epoch", required=True)
    args = parser.parse_args()
    if not args.epoch.isdigit():
        parser.error("Source epoch must be Unix seconds")
    cache = Path(os.environ["GRADLE_USER_HOME"])
    environment = prepare(args.source, args.workspace, cache, args.epoch)
    environment["DYAPP_CHECK_LOG_DIR"] = str(args.reports / "check-output")
    collect_maps = environment.pop("DYAPP_ANDROID_LINK_MAPS", "") == "1"
    if collect_maps:
        maps = args.reports / "jni-diagnostics"
        maps.mkdir()
        environment["DYAPP_ANDROID_LINK_MAPS"] = str(maps)
    result = subprocess.run(
        [
            "bash",
            str(args.workspace / "tools/scripts/build-android-release.sh"),
            "--ci",
            "--raw",
            str(args.reports),
        ],
        cwd=args.workspace,
        env=environment,
        check=False,
    ).returncode
    if result == 0 and collect_maps:
        retain_jni_evidence(args.workspace, args.reports)
    return result


if __name__ == "__main__":
    raise SystemExit(main())
