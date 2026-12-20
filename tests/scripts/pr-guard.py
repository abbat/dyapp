"""Review aid for untrusted PRs; run this from the base commit."""

from __future__ import annotations

from typing import TYPE_CHECKING

import datetime as dt
import json
import os
import re
import subprocess
import sys
import tomllib
from urllib.parse import quote
from urllib.request import Request, urlopen

from binary_policy import history_failures

if TYPE_CHECKING:
    import policy_contracts as pc

CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
CRATES_API = "https://crates.io/api/v1/crates"
GUARD_FILES = {
    ".github/workflows/pr-guard.yml",
    "tests/scripts/pr-guard.py",
    "tests/scripts/binary_policy.py",
}
INFRA_PREFIXES = (
    ".github/",
    ".agents/",
    ".claude/",
    "docker/",
    "packaging/debian/",
    "scripts/",
    "tools/docker/",
    "tests/docker/",
    "tools/scripts/",
    "tests/scripts/",
    "docs/agents/",
)
ANDROID_TESTS = "clients/android/app/src/androidTest/kotlin/com/dyapp"
IOS_UI_TESTS = "clients/ios/UITests"
INFRA_FILES = {
    "Makefile",
    "AGENTS.md",
    "CLAUDE.md",
    "deny.toml",
    ".pre-commit-config.yaml",
    f"{ANDROID_TESTS}/NetworkDraftTests.kt",
    f"{ANDROID_TESTS}/ReadmeVisualTests.kt",
    f"{ANDROID_TESTS}/SearchPaginationTests.kt",
    f"{IOS_UI_TESTS}/LocalCollectionUITests.swift",
    f"{IOS_UI_TESTS}/Reveal.swift",
    f"{IOS_UI_TESTS}/RevealViewport.swift",
    f"{IOS_UI_TESTS}/SearchUITests.swift",
    "clients/desktop/ui-tests/chats.js",
    "clients/desktop/ui-tests/criteria-modal.js",
    "clients/desktop/ui-tests/foundation.js",
    "clients/desktop/ui-tests/main.js",
    "clients/desktop/ui-tests/media-cache.js",
    "clients/desktop/ui-tests/photos.js",
    "clients/desktop/ui-tests/mod.rs",
    "clients/desktop/ui-tests/readme-capture.js",
    "rust/client/examples/android_search_pages.rs",
    "tests/test_android_hardening.py",
    "tests/test_android_visual_producer.py",
    "tests/test_ci_setup.py",
    "tests/test_desktop_keyring_readiness.py",
    "tests/test_final_check_output.py",
    "tests/test_macos_bundle.py",
    "tests/test_pr_guard.py",
    "tests/test_release_checklist.py",
    "tests/test_test_runners.py",
}
UI_TEST_FILES = {
    "tests/scripts/check-layout.py",
    "tests/scripts/prototype-shots.py",
    "tests/scripts/prototype_keyboard.py",
    "tests/scripts/prototype_keyboard_fixtures.py",
    "tests/scripts/prototype_screens.py",
}
SHA = re.compile(r"[0-9a-f]{40}\Z")
PATH_CONFLICT = (
    "Infrastructure changes need a separate pull request "
    "from code and dependencies"
)


def git(*args: str) -> bytes:
    result = subprocess.run(["git", *args], capture_output=True, check=False)
    if result.returncode:
        raise ValueError(result.stderr.decode(errors="replace").strip())
    return result.stdout


def kind(path: "str") -> "str":
    if path.startswith("docs/") and not path.startswith("docs/agents/"):
        return "docs"
    if path.endswith("Cargo.lock") or path.endswith("Cargo.toml"):
        return "deps"
    if path in UI_TEST_FILES:
        return "code"
    if path in INFRA_FILES or path.startswith(INFRA_PREFIXES):
        return "infra"
    if path.startswith("rust-toolchain"):
        return "infra"
    return "code"


def packages(sha: str, path: str) -> pc.Packages:
    exists = subprocess.run(
        ["git", "cat-file", "-e", f"{sha}:{path}"],
        capture_output=True,
        check=False,
    )
    if exists.returncode:
        return {}
    data = tomllib.loads(git("show", f"{sha}:{path}").decode("utf-8"))
    return {
        (p["name"], p["version"], p.get("source")): p
        for p in data.get("package", [])
    }


def published(name: str, version: str, api: str) -> dt.datetime:
    url = f"{api.rstrip('/')}/{quote(name, safe='')}/{quote(version, safe='')}"
    request = Request(url, headers={"User-Agent": "dyapp-pr-guard/1"})
    with urlopen(request, timeout=10) as response:
        payload = response.read(1_000_001)
    if len(payload) > 1_000_000:
        raise ValueError("crates.io response too large")
    value = json.loads(payload)["version"]["created_at"]
    return dt.datetime.fromisoformat(value.replace("Z", "+00:00"))


def dependency_changes(
    before: pc.Packages,
    after: pc.Packages,
    path: str,
    api: str,
    now: dt.datetime,
) -> tuple[list[str], list[str]]:
    errors, changed = [], []
    for key, package in sorted(after.items()):
        if key in before:
            if package.get("checksum") != before[key].get("checksum"):
                errors.append(
                    f"{path}: checksum changed without a "
                    f"version change: {key[0]} {key[1]}"
                )
            continue
        name, version, source = key
        changed.append(f"{path}: {name} {version} ({source or 'workspace'})")
        if source is None:
            continue
        if source != CRATES_IO:
            errors.append(
                f"{path}: non-crates.io source: {name} {version}: {source}"
            )
            continue
        try:
            age = now - published(name, version, api)
            if age < dt.timedelta(days=14):
                errors.append(
                    f"{path}: {name} {version} is younger than 14 days"
                )
        except (OSError, ValueError, KeyError, json.JSONDecodeError) as error:
            errors.append(
                f"{path}: cannot verify age of {name} {version}: {error}"
            )
    return errors, changed


def native_regressions(paths: list[str]) -> set[str]:
    ui_regressions = set()
    if "clients/ios/DYApp/PlacePicker.swift" in paths:
        ui_regressions.update(
            {
                f"{IOS_UI_TESTS}/LocalCollectionUITests.swift",
                f"{IOS_UI_TESTS}/SearchUITests.swift",
            }
        )
    interest_editor = {
        "clients/ios/DYApp/ProfileExtraFields.swift",
        f"{IOS_UI_TESTS}/ProfileInterestUITests.swift",
    }
    if interest_editor.issubset(paths):
        ui_regressions.add(f"{IOS_UI_TESTS}/SearchUITests.swift")
    if "clients/ios/DYApp/SearchView.swift" in paths:
        ui_regressions.add(f"{IOS_UI_TESTS}/SearchUITests.swift")
    if "clients/desktop/ui/search-employers.js" in paths:
        ui_regressions.add("clients/desktop/ui-tests/main.js")
    saved_profiles = {
        "clients/desktop/ui/saved-profiles.js",
        "clients/desktop/ui-tests/names-actions-smoke.js",
    }
    if saved_profiles.issubset(paths):
        ui_regressions.update(
            {
                "clients/desktop/ui-tests/chats.js",
                "tests/scripts/desktop-smoke.py",
            }
        )
    android_editor = {
        "clients/android/app/src/main/kotlin/com/dyapp/EmployerFilter.kt",
        f"{ANDROID_TESTS}/EmployerSearchTests.kt",
    }
    if android_editor.issubset(paths):
        ui_regressions.update(
            {
                "rust/client/examples/android_search_pages.rs",
                "tests/scripts/android-test-in-container.sh",
            }
        )
    return ui_regressions


def path_conflicts(paths: list[str]) -> dict[str, list[str]]:
    """Group conflicting paths without Git or registry calls."""
    regressions = native_regressions(paths)
    groups: dict[str, list[str]] = {}
    for path in sorted(paths):
        group = kind(path)
        if path not in regressions and group != "docs":
            groups.setdefault(group, []).append(path)
    return groups if "infra" in groups and len(groups) > 1 else {}


def check(
    base: "str",
    head: "str",
    api: "str | None" = None,
    now: "dt.datetime | None" = None,
) -> "bool":
    api = api or os.environ.get("PR_GUARD_CRATES_API", CRATES_API)
    if not SHA.fullmatch(base) or not SHA.fullmatch(head):
        raise ValueError("base and head must be full commit hashes")
    now = now or dt.datetime.now(dt.timezone.utc)
    common = git("merge-base", base, head).decode().strip()
    diff = git("diff", "--name-only", "--no-renames", "-z", common, head)
    paths = [p.decode("utf-8") for p in diff.split(b"\0") if p]
    errors = history_failures(base, head)
    if path_conflicts(paths):
        errors.append(PATH_CONFLICT)
    warning = bool(GUARD_FILES.intersection(paths))
    changed = []
    for path in sorted(p for p in paths if p.endswith("Cargo.lock")):
        before, after = packages(common, path), packages(head, path)
        failures, packages_changed = dependency_changes(
            before, after, path, api, now
        )
        errors.extend(failures)
        changed.extend(packages_changed)
    lines = ["## Pull request guard", "", f"Changed paths: {len(paths)}.", ""]
    if warning:
        warning_text = (
            "⚠️ This PR changes the guard itself; review its "
            "workflow and script manually."
        )
        lines += [warning_text, ""]
    lines += ["### Dependency changes", ""]
    lines += [*(f"- {item}" for item in changed)] if changed else ["- None"]
    lines += ["", "### Result", ""]
    lines += [f"- FAIL: {error}" for error in errors] if errors else ["- PASS"]
    summary = "\n".join(lines) + "\n"
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(
            os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8"
        ) as output:
            output.write(summary)
    print(summary)
    return not errors


if __name__ == "__main__":
    try:
        success = (
            check(sys.argv[1], sys.argv[2]) if len(sys.argv) == 3 else False
        )
        if len(sys.argv) != 3:
            print("usage: pr-guard.py BASE_SHA HEAD_SHA", file=sys.stderr)
    except (
        OSError,
        subprocess.SubprocessError,
        ValueError,
        UnicodeError,
        tomllib.TOMLDecodeError,
    ) as error:
        print(f"pr-guard: {error}", file=sys.stderr)
        success = False
    sys.exit(0 if success else 1)
