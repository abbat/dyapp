"""Reject unowned palette, typography and shared-spacing literals."""

import argparse
from pathlib import Path
import re

ANDROID = Path("clients/android/app/src/main/kotlin")
APPLE = Path("clients/ios/DYApp")
DESKTOP = Path("clients/desktop/ui")
GENERATED_ANDROID = {
    "clients/android/app/src/main/kotlin/com/dyapp/ui/theme/Color.kt",
    "clients/android/app/src/main/kotlin/com/dyapp/Spacing.kt",
    "clients/android/app/src/main/kotlin/com/dyapp/ui/theme/Type.kt",
}
RAW_COLOR = re.compile(r"Color\(\s*0x[0-9A-Fa-f]+\s*\)")
SHARED_DP = re.compile(r"\b(?:4|8|12|16|24)\.dp\b")
RAW_SP = re.compile(r"\b\d+(?:\.\d+)?\.sp\b")
SHARED_POINTS = re.compile(r"\b(?:4|8|12|16|24)\b")
RAW_HEX = re.compile(r"#[0-9A-Fa-f]{3,8}\b")
ALLOWED_SCRIM = {
    "clients/desktop/ui/shell.css": {"#0003", "#0005", "#0006"},
}
ALLOWED_COMPONENT = {
    "clients/android/app/src/main/kotlin/com/dyapp/ChatPhotoBubble.kt": (
        "Modifier.blur(24.dp)",
    ),
    (ANDROID / "com/dyapp" / "IdentitySettingsScreen.kt").as_posix(): (
        "Modifier.size(24.dp)",
    ),
}


def android_errors(root: Path) -> list[str]:
    errors = []
    for path in sorted((root / ANDROID).rglob("*.kt")):
        relative = path.relative_to(root).as_posix()
        if relative in GENERATED_ANDROID:
            continue
        for line_number, line in enumerate(path.read_text().splitlines(), 1):
            candidate = line
            for fragment in ALLOWED_COMPONENT.get(relative, ()):
                candidate = candidate.replace(fragment, "")
            if (
                RAW_COLOR.search(candidate)
                or SHARED_DP.search(candidate)
                or RAW_SP.search(candidate)
            ):
                errors.append(
                    f"{relative}:{line_number}: unowned Android design literal"
                )
    return errors


def apple_errors(root: Path) -> list[str]:
    errors = []
    for path in sorted((root / APPLE).rglob("*.swift")):
        relative = path.relative_to(root).as_posix()
        for line_number, line in enumerate(path.read_text().splitlines(), 1):
            spacing = "spacing:" in line or ".padding(" in line
            if RAW_COLOR.search(line) or (
                spacing and SHARED_POINTS.search(line)
            ):
                errors.append(
                    f"{relative}:{line_number}: unowned Apple design literal"
                )
    return errors


def desktop_errors(root: Path) -> list[str]:
    errors = []
    for path in sorted((root / DESKTOP).glob("*.css")):
        relative = path.relative_to(root).as_posix()
        if relative == "clients/desktop/ui/design-tokens.css":
            continue
        allowed = ALLOWED_SCRIM.get(relative, set())
        for line_number, line in enumerate(path.read_text().splitlines(), 1):
            if any(color not in allowed for color in RAW_HEX.findall(line)):
                errors.append(
                    f"{relative}:{line_number}: unowned Desktop color"
                )
    return errors


def policy_errors(root: Path) -> list[str]:
    return android_errors(root) + apple_errors(root) + desktop_errors(root)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--root", type=Path, default=Path(__file__).resolve().parents[2]
    )
    args = parser.parse_args()
    errors = policy_errors(args.root.resolve())
    for error in errors:
        print(error)
    if errors:
        return 1
    print("OK design token policy")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
