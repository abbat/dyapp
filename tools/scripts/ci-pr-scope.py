"""Select CI job groups for a pull request from its complete Git diff."""

import json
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
    if path in {b"README.md", b".github/SECURITY.md"} or (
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


CODEQL_LANGUAGES = ("rust", "python", "actions", "javascript-typescript")
AUXILIARY_CHECKS = frozenset(
    (
        *CODEQL_LANGUAGES,
        "kotlin",
        "swift",
        "rust-analysis",
        "audit",
        "sbom",
        "python-lint",
    )
)


def auxiliary_path_checks(path: bytes) -> frozenset[str]:
    group = path_scope(path)
    if group == "docs":
        return frozenset()
    if group == "guard":
        return frozenset(("python", "actions", "python-lint"))
    if group == "desktop":
        if path.endswith(b".py"):
            return frozenset(("python", "python-lint"))
        if path.endswith(b".js"):
            return frozenset(("javascript-typescript",))
    if path.startswith(b"clients/ios/") and path.endswith(b".swift"):
        return frozenset(("swift",))
    if path.startswith(b"clients/android/app/src/") and path.endswith(
        (b".kt", b".java")
    ):
        return frozenset(("kotlin",))
    return AUXILIARY_CHECKS


def auxiliary_checks(paths: list[bytes]) -> frozenset[str]:
    if not paths:
        return AUXILIARY_CHECKS
    return frozenset().union(*(auxiliary_path_checks(path) for path in paths))


def changed_paths(base: str, head: str) -> list[bytes]:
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
    return changed.split(b"\0")[:-1]


def pull_request_scope(base: str, head: str) -> str:
    return scope(changed_paths(base, head))


def main() -> None:
    result = "full"
    selected = AUXILIARY_CHECKS
    if os.environ["GITHUB_EVENT_NAME"] == "pull_request":
        paths = changed_paths(*sys.argv[1:])
        result = scope(paths)
        selected = auxiliary_checks(paths)
    output_path = Path(os.environ["GITHUB_OUTPUT"])
    with output_path.open("a", encoding="utf-8") as output:
        print(f"scope={result}", file=output)
        languages = [
            language for language in CODEQL_LANGUAGES if language in selected
        ]
        print(f"languages={json.dumps(languages)}", file=output)
        for check in sorted(AUXILIARY_CHECKS.difference(CODEQL_LANGUAGES)):
            print(f"{check}={str(check in selected).lower()}", file=output)


if __name__ == "__main__":
    main()
