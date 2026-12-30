#!/usr/bin/env python3
"""Wait for Apple and Android runtime tests of a release tag's own CI run.

Usage: wait-native-ci.py TAG COMMIT
Needs gh authentication. The tag's ci.yml run already holds these tests, so a
release does not start duplicate Apple jobs or Android emulators.
The job's time limit bounds the wait, as a run can queue for hours.
"""

from __future__ import annotations

import json
import subprocess
import sys
import time
from collections.abc import Callable, Sequence
from typing import TYPE_CHECKING, Literal, cast

if TYPE_CHECKING:
    from ci_contracts import Job, JobPage, RunPage


REPO = "abbat/dyapp"
REQUIRED = {
    "native - macos",
    "native - ios build",
    "native - ios",
    "native - ios launch",
    "native - ios chats",
    "native - ios conversations",
    "native - ios profile",
    "native - ios search",
    "native - ios settings",
    "native - ios startup",
    "native - ios unit",
    "docker - android-emulator",
    "docker - android-lifecycle",
    "docker - android-permissions",
}
POLL_SECONDS = 60


def verdict(
    runs: Sequence[tuple[str, Sequence[Job]]],
) -> Literal["passed", "waiting", "failed"]:
    """One status and job list per run. Required jobs must pass together."""
    waiting = not runs
    for status, jobs in runs:
        found = {job["name"]: job for job in jobs if job["name"] in REQUIRED}
        if set(found) != REQUIRED:
            waiting |= status != "completed"
        elif all(
            job["status"] == "completed" and job["conclusion"] == "success"
            for job in found.values()
        ):
            return "passed"
        elif any(job["status"] != "completed" for job in found.values()):
            waiting = True
    return "waiting" if waiting else "failed"


def api(path: str) -> RunPage | JobPage:
    result: RunPage | JobPage = json.loads(
        subprocess.run(
            ["gh", "api", path], check=True, capture_output=True, timeout=60
        ).stdout
    )
    return result


def tag_runs(
    tag: str, commit: str, fetch: Callable[[str], RunPage | JobPage] = api
) -> list[tuple[str, list[Job]]]:
    listed = cast(
        "RunPage",
        fetch(
            f"repos/{REPO}/actions/workflows/ci.yml/runs"
            f"?event=push&head_sha={commit}&branch={tag}"
        ),
    )
    return [
        (
            run["status"],
            cast(
                "JobPage",
                fetch(
                    f"repos/{REPO}/actions/runs/{run['id']}/jobs?per_page=100"
                ),
            )["jobs"],
        )
        for run in listed["workflow_runs"]
        if run["head_sha"] == commit and run["event"] == "push"
    ]


def main() -> int:
    if len(sys.argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    while True:
        try:
            result = verdict(tag_runs(sys.argv[1], sys.argv[2]))
        except (
            OSError,
            ValueError,
            KeyError,
            TypeError,
            subprocess.SubprocessError,
        ) as error:
            # A passing gate must not be lost to one failed request.
            print(f"retrying after: {error}", flush=True)
            result = "waiting"
        print(result, flush=True)
        if result != "waiting":
            return 0 if result == "passed" else 1
        time.sleep(POLL_SECONDS)


if __name__ == "__main__":
    sys.exit(main())
