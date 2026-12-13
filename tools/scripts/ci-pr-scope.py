"""Select CI job groups for a pull request from its complete Git diff."""

import os
import re
import subprocess
import sys
from pathlib import Path


def scope(paths: list[bytes]) -> str:
    platforms = set()
    for path in paths:
        if path.startswith(b"clients/ios/") and path.endswith(b".swift"):
            platforms.add("ios")
        elif path.startswith(b"clients/android/app/src/") and path.endswith(
            (b".kt", b".java")
        ):
            platforms.add("android")
        else:
            return "full"
    if len(platforms) == 2:
        return "mobile"
    return next(iter(platforms), "full")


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
