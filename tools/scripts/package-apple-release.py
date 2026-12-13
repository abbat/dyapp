"""Verify Apple bundle structure and archive unsigned CI Release packages."""

import argparse
import os
import plistlib
import shutil
import stat
import struct
import subprocess
import zipfile
from collections.abc import Iterable
from pathlib import Path

PLATFORMS = {
    "ios": ("iphoneos", {"arm64"}),
    "macos": ("macosx", {"arm64", "x86_64"}),
}


def executable(app: Path, target: str) -> Path:
    if app.is_symlink() or not app.is_dir() or app.name != "DYApp.app":
        raise ValueError("Expected a real DYApp.app directory")
    content = app if target == "ios" else app / "Contents"
    metadata = plistlib.loads((content / "Info.plist").read_bytes())
    if metadata.get("DTPlatformName") != PLATFORMS[target][0]:
        raise ValueError(f"{target}: wrong or missing build platform")
    if target == "ios" and (
        "UIFileSharingEnabled" in metadata
        or "LSSupportsOpeningDocumentsInPlace" in metadata
    ):
        raise ValueError(
            "iOS release bundles must omit the Debug Files-sharing keys"
        )
    name = metadata.get("CFBundleExecutable")
    if not isinstance(name, str) or not name or name in {".", ".."}:
        raise ValueError("Missing executable basename")
    if Path(name).name != name:
        raise ValueError("Executable must be a basename")
    binary = content / name if target == "ios" else content / "MacOS" / name
    binary.resolve().relative_to(app.resolve())
    if not binary.is_file() or binary.stat().st_size == 0:
        raise ValueError("Missing or empty application executable")
    if not binary.stat().st_mode & stat.S_IXUSR:
        raise ValueError("Application binary is not executable")
    return binary


def package(
    app: Path, target: str, destination: Path, architectures: Iterable[str]
) -> None:
    executable(app, target)
    if set(architectures) != PLATFORMS[target][1]:
        raise ValueError(f"{target}: incorrect executable architectures")
    root = app.resolve()
    if destination.resolve().is_relative_to(root):
        raise ValueError("Archive output must be outside the app")
    members = sorted(app.rglob("*"))
    for member in members:
        if member.is_symlink():
            member.resolve().relative_to(root)
    destination.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(destination, "x") as archive:
        for member in members:
            if member.is_dir() and not member.is_symlink():
                continue
            relative = member.relative_to(app).as_posix()
            name = f"{app.name}/{relative}"
            if target == "ios":
                name = f"Payload/{name}"
            info = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
            info.create_system = 3
            info.external_attr = member.lstat().st_mode << 16
            info.compress_type = zipfile.ZIP_DEFLATED
            if member.is_symlink():
                archive.writestr(info, os.fsencode(os.readlink(member)))
            else:
                info.file_size = member.stat().st_size
                with (
                    member.open("rb") as source,
                    archive.open(info, "w") as out,
                ):
                    shutil.copyfileobj(source, out)


def verify_ios_icon(destination: Path) -> None:
    prefix = "Payload/DYApp.app/"
    with zipfile.ZipFile(destination) as archive:
        metadata = plistlib.loads(archive.read(prefix + "Info.plist"))
        primary = metadata.get("CFBundleIcons", {}).get(
            "CFBundlePrimaryIcon", {}
        )
        names = primary.get("CFBundleIconFiles", [])
        if primary.get("CFBundleIconName") != "AppIcon" or not names:
            raise ValueError("iOS IPA is missing the AppIcon declaration")
        catalog = archive.read(prefix + "Assets.car")
        if not catalog.startswith(b"BOMStore"):
            raise ValueError("iOS IPA is missing a compiled asset catalog")
        entries = set(archive.namelist())
        for name in names:
            candidates = (
                prefix + name + scale + ".png" for scale in ("", "@2x", "@3x")
            )
            if not any(
                entry in entries
                and archive.read(entry).startswith(b"\x89PNG\r\n\x1a\n")
                for entry in candidates
            ):
                raise ValueError(
                    f"iOS IPA is missing the primary icon resource {name}"
                )


def verify_ios_hardening(destination: Path, binary_name: str) -> None:
    with (
        zipfile.ZipFile(destination) as archive,
        archive.open(f"Payload/DYApp.app/{binary_name}") as binary,
    ):
        header = binary.read(32)
    if len(header) != 32 or header[:4] != b"\xcf\xfa\xed\xfe":
        raise ValueError("iOS IPA executable is not a thin 64-bit Mach-O")
    cpu, _, filetype, _, _, flags, _ = struct.unpack_from("<7I", header, 4)
    if cpu != 0x0100000C or filetype != 2:
        raise ValueError("iOS IPA must contain an arm64 Mach-O executable")
    if not flags & 0x200000:  # MH_PIE
        raise ValueError("iOS IPA executable must be position-independent")
    if flags & 0x20000:  # MH_ALLOW_STACK_EXECUTION
        raise ValueError("iOS IPA executable allows stack execution")


def main() -> "int":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", choices=PLATFORMS)
    parser.add_argument("app", type=Path)
    parser.add_argument("destination", type=Path)
    args = parser.parse_args()
    try:
        if os.environ.get("GITHUB_ACTIONS") != "true":
            raise ValueError("Native Apple packaging requires approved CI")
        binary = executable(args.app, args.target)
        architectures = subprocess.check_output(
            ["xcrun", "lipo", "-archs", str(binary)],
            text=True,
            stderr=subprocess.PIPE,
        ).split()
        package(args.app, args.target, args.destination, architectures)
        if args.target == "ios":
            verify_ios_icon(args.destination)
            verify_ios_hardening(args.destination, binary.name)
    except (
        KeyError,
        OSError,
        ValueError,
        zipfile.BadZipFile,
        subprocess.CalledProcessError,
    ) as error:
        print("FAIL apple-package: bundle verification or archiving failed")
        print("FIX: docs/development/build.md#unsigned-apple-release-packages")
        print("DETAILS:")
        print(str(error))
        return 1
    print(f"OK apple-package {args.target}")
    return 0


if __name__ == "__main__":
    from check_dispatch import wrap

    wrap("apple-package")
    raise SystemExit(main())
