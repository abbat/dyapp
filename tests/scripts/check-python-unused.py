"""Fail on unused Python definitions reported by the pinned Vulture."""

from __future__ import annotations

import ast
import os
from pathlib import Path
import re
import subprocess
import sys
from collections.abc import Iterable

WHEEL = "/opt/dyapp-vulture.whl"
DEFINITION = re.compile(
    r"^([^:]+):(\d+): unused (class|function|method|property) '(\w+)' "
    r"\(\d+% confidence\)$"
)

# Types consumed through quoted, qualified annotations or typed casts.
TYPE_REFERENCES = {
    "tests/fixture_contracts.py": {
        "AppleSummary",
        "Budget",
        "ByteRunner",
        "CoverageReport",
        "GapFixture",
        "GitHubRelease",
        "ManifestRecord",
        "PreviousFeed",
        "ProcessOptions",
        "QuorumMember",
        "StorageOptions",
    },
    "tools/scripts/backup_contracts.py": {"PreflightModule"},
    "tools/scripts/desktop_contracts.py": {"NativeSmoke"},
    "tools/scripts/network_contracts.py": {"NetworkHarness"},
    "tools/scripts/release_contracts.py": {
        "AndroidPackageModule",
        "AttestationModule",
        "CandidateModule",
        "FeedModule",
        "InventoryModule",
    },
}

# These methods are called by the standard library's parser or HTTP dispatch.
CALLBACKS = {
    "tests/scripts/android-mail-idle.py": {("Probe", "do_GET")},
    "tests/scripts/check-repository.py": {
        ("_Visible", "handle_data"),
        ("_Visible", "handle_endtag"),
        ("_Visible", "handle_starttag"),
    },
    "tests/scripts/mailbox_refusal_fixture.py": {
        ("MailboxControl", "do_POST"),
        ("MailboxControl", "log_message"),
    },
    "tests/scripts/sticker_media_fixture.py": {("ExpireSticker", "do_POST")},
    "tests/test_desktop_stylesheets.py": {("Stylesheets", "handle_starttag")},
    "tests/test_desktop_ui_test.py": {
        ("ModuleScripts", "handle_starttag"),
        ("Navigation", "handle_starttag"),
    },
    "tests/test_prototype_keys.py": {("PrototypeKeys", "handle_starttag")},
    "tools/scripts/stage-update-feed.py": {("NoRedirect", "redirect_request")},
    "tools/scripts/ui-inventory.py": {
        ("Page", "handle_endtag"),
        ("Page", "handle_starttag"),
    },
}


def discovered_test(path: Path, node: ast.ClassDef) -> bool:
    # unittest discovers TestCase subclasses in tests/test_*.py by their base.
    return (
        path.parent == Path("tests")
        and path.match("test_*.py")
        and any(
            ast.unparse(base) in {"TestCase", "unittest.TestCase"}
            for base in node.bases
        )
    )


def class_line(node: ast.ClassDef) -> int:
    return min(
        (decorator.lineno for decorator in node.decorator_list),
        default=node.lineno,
    )


def allowed_locations(path: Path) -> set[tuple[int, str]]:
    tree = ast.parse(path.read_bytes(), filename=str(path))
    candidates = TYPE_REFERENCES.get(path.as_posix(), set())
    classes = [
        node for node in ast.walk(tree) if isinstance(node, ast.ClassDef)
    ]
    allowed = {
        (class_line(node), node.name)
        for node in classes
        if node.name in candidates or discovered_test(path, node)
    }
    methods = CALLBACKS.get(path.as_posix(), set())
    allowed.update(
        (method.lineno, method.name)
        for node in classes
        for method in node.body
        if isinstance(method, ast.FunctionDef)
        and (node.name, method.name) in methods
    )
    return allowed


def unused_definitions(lines: Iterable[str]) -> Iterable[str]:
    allowed: dict[Path, set[tuple[int, str]]] = {}
    for line in lines:
        match = DEFINITION.fullmatch(line)
        if match is None:
            continue
        filename, lineno, _, name = match.groups()
        path = Path(filename)
        if path not in allowed:
            allowed[path] = allowed_locations(path)
        if (int(lineno), name) not in allowed[path]:
            yield line


def main() -> int:
    wheel = os.environ.get("DYAPP_VULTURE_WHEEL", WHEEL)
    result = subprocess.run(
        [sys.executable, "-B", "-m", "vulture", "tests", "tools"],
        env=dict(os.environ, PYTHONPATH=wheel),
        stdout=subprocess.PIPE,
        text=True,
        check=False,
    )
    if result.returncode not in {0, 3}:
        print(result.stdout, end="", file=sys.stderr)
        return result.returncode
    errors = list(unused_definitions(result.stdout.splitlines()))
    for error in errors:
        print(error)
    return int(bool(errors))


if __name__ == "__main__":
    raise SystemExit(main())
