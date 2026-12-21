#!/usr/bin/env python3
"""Verify native screenshot receipts and compose README illustrations."""

from __future__ import annotations

import argparse
import hashlib
from io import BytesIO
from itertools import product
import json
from pathlib import Path
import re
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from PIL import Image

LANGUAGES = ("en", "ru")
DESKTOP_SCREENS = ("search", "chat")
ANDROID_SCREENS = ("matched-profile", "chat")
DESKTOP_WIDTHS = (440, 1280)
ANDROID_WIDTHS = (360, 412)
SHA256 = re.compile(r"[a-f0-9]{64}")


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def png(data: bytes) -> Image.Image:
    from PIL import Image

    with Image.open(BytesIO(data), formats=["PNG"]) as image:
        return image.convert("RGB")


def desktop_frames(root: Path, source: str) -> tuple[str, dict[str, str]]:
    receipt = json.loads((root / "receipt.json").read_text())
    executable = receipt.get("executable_sha256", "")
    if (
        receipt.get("source_sha") != source
        or receipt.get("theme") != "light"
        or receipt.get("font_percent") != 100
        or not isinstance(executable, str)
        or SHA256.fullmatch(executable) is None
    ):
        raise ValueError(
            "Desktop receipt has the wrong source or display settings"
        )
    expected = {
        f"readme-{screen}-{language}-{width}.png": width
        for screen, language, width in product(
            DESKTOP_SCREENS, LANGUAGES, DESKTOP_WIDTHS
        )
    }
    captures = receipt.get("captures")
    if not isinstance(captures, dict) or set(captures) != set(expected):
        raise ValueError("Incomplete Desktop frame inventory")
    result = {}
    for name, width in expected.items():
        data = (root / name).read_bytes()
        checksum = digest(data)
        if captures[name] != checksum or png(data).size != (width, 1400):
            raise ValueError(
                f"Desktop frame differs from its capture receipt: {name}"
            )
        result[name] = checksum
    return executable, result


def android_frames(root: Path, source: str, width: int) -> dict[str, str]:
    manifest = json.loads((root / "manifest.json").read_text())
    if (
        manifest.get("source_sha") != source
        or manifest.get("requested_width_dp") != width
        or manifest.get("complete") is not True
    ):
        raise ValueError(
            f"Android {width} dp capture does not match the requested source"
        )
    expected = {
        f"{screen}-{language}-{width}-light-100-top.png"
        for screen, language in product(ANDROID_SCREENS, LANGUAGES)
    }
    result = {}
    for frame in manifest["frames"]:
        name = frame.get("file")
        if name not in expected or name in result:
            raise ValueError(f"Unexpected or duplicate Android frame: {name}")
        data = (root / name).read_bytes()
        if (
            frame.get("viewport_width_dp") != width
            or frame.get("font_percent") != 100
            or frame.get("actual_font_scale") != 1
            or png(data).size
            != (frame.get("pixel_width"), frame.get("pixel_height"))
        ):
            raise ValueError(
                f"Android frame differs from its capture manifest: {name}"
            )
        result[name] = digest(data)
    if set(result) != expected:
        raise ValueError(f"Incomplete Android {width} dp frame inventory")
    return result


def resized(path: Path, width: int) -> Image.Image:
    from PIL import Image

    image = png(path.read_bytes())
    return image.resize(
        (width, round(image.height * width / image.width)),
        Image.Resampling.LANCZOS,
    )


def pair(desktop: Path, android: Path, output: Path) -> None:
    from PIL import Image

    wide, narrow = resized(desktop, 768), resized(android, 288)
    padding = 12
    canvas = Image.new(
        "RGB",
        (
            wide.width + narrow.width + 3 * padding,
            max(wide.height, narrow.height) + 2 * padding,
        ),
        "#eff1f5",
    )
    canvas.paste(wide, (padding, padding))
    canvas.paste(narrow, (wide.width + 2 * padding, padding))
    canvas.save(output, "WEBP", quality=88, method=6)


def compose(
    source: str, desktop: Path, android: dict[int, Path], output: Path
) -> None:
    if re.fullmatch(r"[a-f0-9]{40}", source) is None:
        raise ValueError("Expected an exact commit SHA")
    executable, desktop_captures = desktop_frames(desktop, source)
    captures = {"desktop": desktop_captures}
    for width in ANDROID_WIDTHS:
        captures[f"android-{width}"] = android_frames(
            android[width], source, width
        )
    output.mkdir(parents=True, exist_ok=False)
    illustrations = {}
    for language, (desktop_screen, android_screen) in product(
        LANGUAGES, zip(DESKTOP_SCREENS, ANDROID_SCREENS, strict=True)
    ):
        desktop_name = f"readme-{desktop_screen}-{language}-1280.png"
        android_name = f"{android_screen}-{language}-412-light-100-top.png"
        target = output / f"{desktop_screen}-{language}.webp"
        pair(desktop / desktop_name, android[412] / android_name, target)
        illustrations[target.name] = {
            "desktop": desktop_name,
            "android": android_name,
            "sha256": digest(target.read_bytes()),
        }
    (output / "manifest.json").write_text(
        json.dumps(
            {
                "source_sha": source,
                "theme": "light",
                "font_percent": 100,
                "desktop_executable_sha256": executable,
                "captures": captures,
                "illustrations": illustrations,
            },
            indent=2,
            sort_keys=True,
        )
        + "\n",
        encoding="utf-8",
    )


def verify_illustrations(source: str, root: Path) -> None:
    manifest = json.loads((root / "manifest.json").read_text())
    if (
        re.fullmatch(r"[a-f0-9]{40}", source) is None
        or manifest.get("source_sha") != source
    ):
        raise ValueError("Illustrations do not match the requested source")
    expected = {
        f"{desktop}-{language}.webp": (
            f"readme-{desktop}-{language}-1280.png",
            f"{android}-{language}-412-light-100-top.png",
        )
        for language, (desktop, android) in product(
            LANGUAGES, zip(DESKTOP_SCREENS, ANDROID_SCREENS, strict=True)
        )
    }
    recorded = manifest.get("illustrations")
    members = {entry.name for entry in root.iterdir()}
    if (
        not isinstance(recorded, dict)
        or set(recorded) != set(expected)
        or members != expected.keys() | {"manifest.json"}
    ):
        raise ValueError("Unexpected release illustration inventory")
    for name, (desktop_frame, android_frame) in expected.items():
        record = recorded[name]
        data = (root / name).read_bytes()
        if (
            not isinstance(record, dict)
            or record.get("desktop") != desktop_frame
            or record.get("android") != android_frame
            or record.get("sha256") != digest(data)
        ):
            raise ValueError(f"Illustration differs from its manifest: {name}")
        if (
            len(data) < 20
            or data[:4] != b"RIFF"
            or data[8:12] != b"WEBP"
            or int.from_bytes(data[4:8], "little") + 8 != len(data)
        ):
            raise ValueError(f"Invalid WebP container: {name}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--source", required=True, help="exact source commit SHA"
    )
    parser.add_argument(
        "--verify-illustrations", type=Path, help="existing output to verify"
    )
    parser.add_argument(
        "--desktop", type=Path, help="Desktop receipt directory"
    )
    for width in ANDROID_WIDTHS:
        parser.add_argument(
            f"--android-{width}",
            type=Path,
            help="validated frame directory",
        )
    parser.add_argument("--output", type=Path, help="new output directory")
    args = parser.parse_args()
    compose_inputs = (
        args.desktop,
        args.android_360,
        args.android_412,
        args.output,
    )
    if args.verify_illustrations is not None:
        if any(compose_inputs):
            parser.error(
                "Use --verify-illustrations without compose arguments"
            )
        from PIL import Image

        verify_illustrations(args.source, args.verify_illustrations)
        for path in sorted(args.verify_illustrations.glob("*.webp")):
            with Image.open(path, formats=["WEBP"]) as image:
                image.load()
        return
    if not all(compose_inputs):
        parser.error(
            "Compose requires --desktop, --android-360, "
            "--android-412 and --output"
        )
    compose(
        args.source,
        args.desktop,
        {360: args.android_360, 412: args.android_412},
        args.output,
    )


if __name__ == "__main__":
    main()
