"""Select CI job groups for a pull request from its complete Git diff."""

import json
import os
import re
import subprocess
import sys
from pathlib import Path


PROTOTYPE_PATHS = {
    b"clients/desktop/prototype/index.html",
    b"clients/android/prototype/index.html",
    b"tests/scripts/check-layout.py",
    b"tests/scripts/prototype-shots.py",
    b"tests/test_layout.py",
    b"tools/scripts/webkit2_contracts.pyi",
}
IOS_TOOLING_PATHS = {
    b"tests/scripts/apple-test-in-ci.py",
    b"tests/scripts/apple_node_readiness.py",
    b"tests/scripts/apple_profile_inventory.py",
    b"tests/scripts/apple_profile_recovery.py",
    b"tests/scripts/apple_profile_recovery_tests.py",
    b"tests/scripts/apple_test_logs.py",
    b"tests/scripts/check-apple-results.py",
}
PYTHON_TEST_PATHS = {
    b"tests/scripts/binary_policy.py",
    b"tests/scripts/check-fast-precommit.py",
    b"tests/scripts/ci-pr-scope-cases.jsonl",
    b"tests/scripts/check-ci-results.py",
    b"tests/scripts/check-core-ci-results.py",
    b"tests/scripts/ci_pr_scope_tests.py",
    b"tests/scripts/core_ci_results_tests.py",
    b"tests/test_final_check_output.py",
    b"tests/test_test_runners.py",
    b"tools/scripts/ci-pr-scope.py",
}
RUST_TEST_PATHS = {
    b"rust/bootstrap/src/storage/released_tests.rs",
    b"rust/client/src/store/boundary_tests.rs",
    b"rust/client/src/store/fixtures/v0.0.1.sql",
    b"rust/client/src/updates/availability/tests.rs",
}
QUALITY_GROUPS = frozenset(("prototype", "python-test", "ios-tooling"))
CORE_JOBS = frozenset(("quality", "build", "mutants", "fuzz"))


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
    if path in {
        b"README.md",
        b".github/SECURITY.md",
        b".github/PULL_REQUEST_TEMPLATE.md",
    } or (path.startswith(b"docs/") and path.endswith(b".md")):
        return "docs"
    if path in PROTOTYPE_PATHS:
        return "prototype"
    if path in IOS_TOOLING_PATHS:
        return "ios-tooling"
    if path in PYTHON_TEST_PATHS:
        return "python-test"
    if path in RUST_TEST_PATHS or path.startswith(
        b"rust/bootstrap/tests/fixtures/bootstrap-v0.0.1/"
    ):
        return "rust-test"
    return platform_path_scope(path)


def platform_path_scope(path: bytes) -> str:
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
    return TOOL_SCOPES.get(path, "full")


def scope(paths: list[bytes]) -> str:
    affected = {path_scope(path) for path in paths}
    if not affected or "full" in affected:
        return "full"
    platforms = (
        affected - QUALITY_GROUPS - {"docs", "guard", "desktop", "rust-test"}
    )
    if "ios-tooling" in affected:
        platforms.add("ios")
    if "desktop" in affected:
        platforms.update(("linux", "macos", "windows"))
    if platforms == {"ios", "android"}:
        return "mobile"
    if platforms:
        return "+".join(sorted(platforms))
    if affected & QUALITY_GROUPS or "rust-test" in affected:
        return "core"
    return "guard" if "guard" in affected else "docs"


def core_jobs(paths: list[bytes]) -> frozenset[str]:
    affected = {path_scope(path) for path in paths} - {"docs", "guard"}
    if not paths or affected - QUALITY_GROUPS - {"rust-test"}:
        return CORE_JOBS
    if "rust-test" in affected:
        return frozenset(("quality", "build"))
    if affected:
        return frozenset(("quality",))
    return frozenset()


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
    if group in QUALITY_GROUPS:
        if path.endswith(b".html"):
            return frozenset(("javascript-typescript",))
        return frozenset(("python", "python-lint"))
    if group == "rust-test":
        return frozenset(("rust", "rust-analysis"))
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


def changed_paths(base: str, candidate: str) -> list[bytes]:
    if not all(
        re.fullmatch(r"[a-f0-9]{40}", sha) for sha in (base, candidate)
    ):
        raise ValueError("Expected complete PR base and merge commit IDs")
    changed = subprocess.check_output(
        [
            "git",
            "diff",
            "--name-only",
            "--no-renames",
            "--no-ext-diff",
            "-z",
            base,
            candidate,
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
    selected_core = CORE_JOBS
    event = os.environ["GITHUB_EVENT_NAME"]
    capture = os.environ.get("README_CAPTURE") == "true"
    if event == "workflow_dispatch" and capture:
        result = "readme-capture"
        selected = frozenset()
        selected_core = frozenset()
    elif event == "pull_request":
        event_base, head = sys.argv[1:]
        candidate = os.environ["GITHUB_SHA"]
        base = verify_merge_candidate(event_base, head, candidate)
        paths = changed_paths(base, candidate)
        result = scope(paths)
        selected = auxiliary_checks(paths)
        selected_core = core_jobs(paths)
    output_path = Path(os.environ["GITHUB_OUTPUT"])
    with output_path.open("a", encoding="utf-8") as output:
        print(f"scope={result}", file=output)
        for job in sorted(CORE_JOBS):
            print(
                f"core-{job}={str(job in selected_core).lower()}", file=output
            )
        languages = [
            language for language in CODEQL_LANGUAGES if language in selected
        ]
        print(f"languages={json.dumps(languages)}", file=output)
        for check in sorted(AUXILIARY_CHECKS.difference(CODEQL_LANGUAGES)):
            print(f"{check}={str(check in selected).lower()}", file=output)


if __name__ == "__main__":
    main()
