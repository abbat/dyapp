"""Select CI job groups for a pull request from its complete Git diff."""

import os
import re
import subprocess
import sys
from pathlib import Path


TOOL_SCOPES = {
    b"tests/scripts/pr-guard.py": "guard",
    b"tests/test_pr_guard.py": "guard",
    b"tools/scripts/build-apple-core.sh": "ios",
    b"tests/scripts/apple-test-in-ci.sh": "ios",
    b"tests/scripts/linux-test.sh": "linux",
    b"tests/scripts/desktop-smoke.py": "desktop",
    b"tests/scripts/desktop-smoke-native.py": "desktop",
    b"tools/scripts/desktop_contracts.py": "desktop",
    b"tools/scripts/build-macos-client.py": "macos",
    b"tests/scripts/check-windows-icon.py": "windows",
}


def path_scope(path: bytes) -> str:
    if path == b"README.md" or (
        path.startswith(b"docs/") and path.endswith(b".md")
    ):
        return "docs"
    if path.startswith(b"clients/desktop/ui-tests/"):
        return "desktop"
    if path.startswith(b"clients/ios/") and path.endswith(b".swift"):
        return "ios"
    if path.startswith(b"clients/android/app/src/") and path.endswith(
        (b".kt", b".java")
    ):
        return "android"
    return TOOL_SCOPES.get(path, "full")


def scope(paths: list[bytes]) -> str:
    affected = {path_scope(path) for path in paths}
    if not affected or "full" in affected:
        return "full"
    platforms = affected - {"docs", "guard", "desktop"}
    if "desktop" in affected:
        platforms.update(("linux", "macos", "windows"))
    if platforms == {"ios", "android"}:
        return "mobile"
    if platforms:
        return "+".join(sorted(platforms))
    return "guard" if "guard" in affected else "docs"


def pull_request_scope(base: str, head: str) -> str:
    if not all(re.fullmatch(r"[a-f0-9]{40}", sha) for sha in (base, head)):
        raise ValueError("Expected complete PR base and head commit IDs")
    changed = subprocess.check_output(
        [
            "git",
            "diff",
            "--name-only",
            "--no-renames",
            "-z",
            f"{base}...{head}",
            "--",
        ]
    )
    return scope(changed.split(b"\0")[:-1])


def main() -> None:
    result = "full"
    if os.environ["GITHUB_EVENT_NAME"] == "pull_request":
        result = pull_request_scope(*sys.argv[1:])
    output_path = Path(os.environ["GITHUB_OUTPUT"])
    with output_path.open("a", encoding="utf-8") as output:
        print(f"scope={result}", file=output)


if __name__ == "__main__":
    main()
