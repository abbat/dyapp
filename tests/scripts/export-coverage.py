"""Retrieve Docker coverage artifacts; the host only copies files."""

import json
from pathlib import Path
from shutil import copyfile
import subprocess
import sys

FILES = ("coverage.txt", "coverage.json", "coverage.lcov")


def export_retained(destination: Path) -> bool:
    root = Path(__file__).resolve().parents[2]
    reports = root / "build/docker-check-reports"
    complete = [
        candidate
        for candidate in reports.glob("run-*/coverage.*")
        if all((candidate / filename).is_file() for filename in FILES)
    ]
    if not complete:
        return False
    source = max(complete, key=lambda candidate: candidate.stat().st_mtime_ns)
    destination.mkdir(parents=True, exist_ok=True)
    for filename in FILES:
        copyfile(source / filename, destination / filename)
    return True


if __name__ == "__main__":
    from check_wrapper import wrap

    wrap("coverage-export")
    if sys.argv[1:] in (["--help"], ["-h"]):
        print("Usage: export-coverage.py [--raw] DESTINATION")
        raise SystemExit(0)
    if len(sys.argv) != 2:
        sys.exit("A coverage export destination is required")
    if export_retained(Path(sys.argv[1])):
        raise SystemExit(0)

output = subprocess.check_output(
    [
        "docker",
        "ps",
        "--all",
        "--quiet",
        "--filter",
        "label=com.docker.compose.project=dyapp",
        "--filter",
        "label=com.docker.compose.service=coverage",
    ],
    text=True,
).splitlines()
if not output:
    sys.exit("No coverage container; report export failed")
container = json.loads(
    subprocess.check_output(["docker", "inspect", output[0]], text=True)
)[0]
variables = dict(item.split("=", 1) for item in container["Config"]["Env"])
run_id = variables.get("COVERAGE_RUN_ID", "")
if len(run_id) != 32 or any(c not in "0123456789abcdef" for c in run_id):
    sys.exit("Coverage container has no valid run ID")
source = f"{output[0]}:/workspace/build/coverage.{run_id}"
destination = Path(sys.argv[1])
destination.mkdir(parents=True, exist_ok=True)
for extension in ("txt", "json", "lcov"):
    filename = f"coverage.{extension}"
    subprocess.run(
        [
            "docker",
            "cp",
            f"{source}/{filename}",
            str(destination / filename),
        ],
        check=True,
    )
