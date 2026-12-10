"""Check and install the iOS simulator app used by native CI."""

import hashlib
import json
import math
import os
import plistlib
from pathlib import Path
import re
import subprocess

from apple_test_logs import reboot_simulator, run


def valid_rect(value: bytes) -> bool:
    x, y, width, height = map(float, value.split(b","))
    return (
        all(map(math.isfinite, (x, y, width, height)))
        and width > 0
        and height > 0
    )


def localized_geometry(
    receipt: bytes, locale: str, *, composer: bool = False
) -> bool:
    suffix = f" locale={locale} actualTextSize=accessibility-medium".encode()
    fields = rb"element=\(([^()]+)\) viewport=\(([^()]+)\)"
    if composer:
        fields += (
            rb" input=\(([^()]+)\) send=\(([^()]+)\) keyboard=\(([^()]+)\)"
        )
    match = re.fullmatch(
        fields + re.escape(suffix),
        receipt.rstrip(),
    )
    if match is None:
        return False
    try:
        x, y, width, height = map(float, match[1].split(b","))
        left, top, view_width, view_height = map(float, match[2].split(b","))
        if composer and not all(
            valid_rect(match[group]) for group in (3, 4, 5)
        ):
            return False
    except ValueError:
        return False
    right, bottom = left + view_width, top + view_height
    coordinates = (x, y, width, height, left, top, right, bottom)
    return (
        all(map(math.isfinite, coordinates))
        and 0 < width
        and 0 < height
        and left <= x <= x + width <= right
        and top <= y <= y + height <= bottom
    )


def record_simulator_provenance(
    attachments: Path,
    apps: list[Path],
    destination: str,
    digests: dict[str, str],
) -> None:
    binaries = [
        app / "DYApp"
        for app in apps
        if app.parent.name.endswith("-iphonesimulator")
    ]
    if len(binaries) != 1:
        raise RuntimeError("Expected one tested iOS simulator application")
    with binaries[0].open("rb") as binary:
        binary_sha256 = hashlib.file_digest(binary, "sha256").hexdigest()
    source = subprocess.check_output(
        ["git", "rev-parse", "HEAD"], text=True
    ).strip()
    if source != os.environ["GITHUB_SHA"]:
        raise RuntimeError(
            "Tested iOS checkout differs from the CI source commit"
        )
    (attachments / "provenance.json").write_text(
        json.dumps(
            {
                "source": source,
                "binary_sha256": binary_sha256,
                "destination": destination,
                "attachment_sha256": digests,
            }
        )
    )


def verify_sticker_fixture_bundle(products: Path) -> None:
    (app,) = products.glob("*-iphonesimulator/DYApp.app")
    metadata = plistlib.loads((app / "Info.plist").read_bytes())
    for key in ("UIFileSharingEnabled", "LSSupportsOpeningDocumentsInPlace"):
        if metadata.get(key) is not True:
            raise RuntimeError(
                f"iOS sticker fixture requires Boolean true for {key}"
            )


def install_simulator_app(
    products: Path, reports: Path, simulator: str
) -> None:
    (app,) = products.glob("*-iphonesimulator/DYApp.app")
    command = ["xcrun", "simctl", "install", simulator, str(app)]
    try:
        run(command, reports / "warm-install.log", timeout=180)
    except RuntimeError as error:
        if not isinstance(error.__cause__, subprocess.TimeoutExpired):
            raise
        recovery = reports / "warm-install-recovery"
        recovery.mkdir()
        reboot_simulator(simulator, recovery)
        run(command, recovery / "install.log", timeout=180)
