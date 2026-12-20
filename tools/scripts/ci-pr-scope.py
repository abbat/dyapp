"""Select CI job groups for a pull request from its complete Git diff."""

import json
import os
import re
import subprocess
import sys
from pathlib import Path


PROTOTYPE_SCOPES = {
    b"clients/desktop/prototype/index.html": "desktop",
    b"clients/android/prototype/index.html": "android",
    b"tests/scripts/check-layout.py": "shared-prototype",
    b"tests/scripts/prototype-shots.py": "shared-prototype",
    b"tests/test_layout.py": "shared-prototype",
}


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
    b"clients/desktop/ui/shell.css": "desktop",
    b"clients/desktop/context_menu.rs": "linux",
    b"clients/desktop/ipc_acl_build.rs": "desktop",
    b"clients/desktop/locale_commands.rs": "desktop",
    b"clients/desktop/main.rs": "desktop",
    b"clients/desktop/tray.rs": "desktop",
    b"clients/desktop/ui/ipc.js": "desktop",
    b"clients/desktop/ui/locale.js": "desktop",
    b"docs/security/untrusted-inputs.csv": "desktop",
    b"tests/test_desktop_smoke_feature.py": "desktop",
    b"tests/scripts/android-test-in-container.sh": "android",
    b"tests/test_macos_bundle.py": "macos",
}


def path_scope(path: bytes) -> str:
    if path in {b"README.md", b".github/SECURITY.md"} or (
        path.startswith(b"docs/") and path.endswith(b".md")
    ):
        return "docs"
    if path.startswith(b"clients/desktop/ui-tests/"):
        return "desktop"
    for platform in ("linux", "macos", "windows"):
        if path.startswith(f"clients/{platform}/".encode()):
            return platform
    if path.startswith(b"clients/ios/") and path.endswith(b".swift"):
        return "ios"
    if path.startswith(b"clients/android/app/src/") and path.endswith(
        (b".kt", b".java")
    ):
        return "android"
    return PROTOTYPE_SCOPES.get(path) or TOOL_SCOPES.get(path, "full")


def scope(paths: list[bytes]) -> str:
    affected = {path_scope(path) for path in paths}
    if not affected or "full" in affected:
        return "full"
    platforms = affected - {"docs", "guard", "desktop", "shared-prototype"}
    if "shared-prototype" in affected:
        platforms.add("android")
    if affected & {"desktop", "shared-prototype"}:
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
    if group == "shared-prototype":
        return frozenset(("python", "python-lint"))
    if path in PROTOTYPE_SCOPES:
        return frozenset(("javascript-typescript",))
    if group == "docs":
        return frozenset()
    if group == "guard":
        return frozenset(("python", "actions", "python-lint"))
    if group in {"desktop", "linux", "macos", "windows"}:
        return desktop_auxiliary_checks(path)
    if path == b"tests/scripts/android-test-in-container.sh":
        return frozenset(("kotlin",))
    if path.startswith(b"clients/ios/") and path.endswith(b".swift"):
        return frozenset(("swift",))
    if path.startswith(b"clients/android/app/src/") and path.endswith(
        (b".kt", b".java")
    ):
        return frozenset(("kotlin",))
    return AUXILIARY_CHECKS


def desktop_auxiliary_checks(path: bytes) -> frozenset[str]:
    if path.endswith(b".py"):
        return frozenset(("python", "python-lint"))
    if path.endswith((b".js", b".css")):
        return frozenset(("javascript-typescript",))
    if path.endswith(b".rs"):
        return frozenset(("rust", "rust-analysis"))
    if path.endswith((b"Cargo.lock", b"Cargo.toml")):
        return frozenset(("rust", "rust-analysis", "audit", "sbom"))
    if path == b"docs/security/untrusted-inputs.csv":
        return frozenset(("rust-analysis",))
    if path == b"clients/linux/icons/icon.png":
        return frozenset()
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


def verify_merge_candidate(event_base: str, head: str, event_sha: str) -> str:
    if not all(
        re.fullmatch(r"[a-f0-9]{40}", sha)
        for sha in (event_base, head, event_sha)
    ):
        raise ValueError(
            "Expected complete PR base, head and merge commit IDs"
        )
    candidate, *parents = subprocess.check_output(
        ["git", "show", "-s", "--format=%H %P", "HEAD"], text=True
    ).split()
    if candidate != event_sha:
        raise ValueError("CI checkout does not match GITHUB_SHA")
    if len(parents) != 2 or parents[1] != head:
        raise ValueError("CI merge candidate does not match the PR head")
    base = parents[0]
    if (
        base != event_base
        and subprocess.run(
            ["git", "merge-base", "--is-ancestor", event_base, base],
            check=False,
        ).returncode
    ):
        raise ValueError(
            "PR event base is not an ancestor of the first parent"
        )
    print(f"PR merge candidate: base={base} head={head} merge={candidate}")
    if base != event_base:
        print(f"PR event base advanced: {event_base} -> {base}")
    return base


def main() -> None:
    result = "full"
    selected = AUXILIARY_CHECKS
    if os.environ["GITHUB_EVENT_NAME"] == "pull_request":
        event_base, head = sys.argv[1:]
        base = verify_merge_candidate(
            event_base, head, os.environ["GITHUB_SHA"]
        )
        paths = changed_paths(base, head)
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
