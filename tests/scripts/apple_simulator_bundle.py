"""Check and install the iOS simulator app used by native CI."""

import plistlib
from pathlib import Path

from apple_test_logs import run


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
    run(
        ["xcrun", "simctl", "install", simulator, str(app)],
        reports / "warm-install.log",
        timeout=180,
    )
