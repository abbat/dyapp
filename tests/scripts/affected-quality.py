"""Run existing cheap checks for a small set of affected paths."""

import argparse
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[2]
SMOKE_CHECK = [
    "python3",
    "-B",
    "-m",
    "unittest",
    "discover",
    "-s",
    "tests",
    "-p",
    "test_desktop_ui_test.py",
]
DISPATCHER_CHECK = [
    "python3",
    "-B",
    "-m",
    "unittest",
    "discover",
    "-s",
    "tests",
    "-p",
    "test_affected_quality.py",
]
DESKTOP_PREFIXES = (
    "clients/desktop/ui/",
    "clients/desktop/ui-tests/",
    "clients/desktop/prototype/",
)
DISPATCHER_PATHS = {
    ".beads/hooks/pre-push",
    "tests/scripts/affected-quality.py",
    "tests/test_affected_quality.py",
}


def commands_for(paths: list[str]) -> list[list[str]] | None:
    """Return cheap checks, or None when validation is deferred to CI."""
    commands = []
    for path in paths:
        if path.startswith(DESKTOP_PREFIXES):
            command = SMOKE_CHECK
        elif path in DISPATCHER_PATHS:
            command = DISPATCHER_CHECK
        else:
            return None
        if command not in commands:
            commands.append(command)
    return commands


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", required=True)
    parser.add_argument("--head", default="HEAD")
    args = parser.parse_args()
    changed = subprocess.check_output(
        [
            "git",
            "diff",
            "--name-only",
            "--no-renames",
            f"{args.base}..{args.head}",
        ],
        cwd=ROOT,
        text=True,
    ).splitlines()
    commands = commands_for(changed)
    if commands is None:
        print("No affected cheap checks; full validation runs in GitHub CI")
        return 0
    for command in commands:
        print("+ " + " ".join(command), flush=True)
        result = subprocess.run(command, cwd=ROOT, check=False)
        if result.returncode:
            return result.returncode
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
