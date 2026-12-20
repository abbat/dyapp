#!/usr/bin/env python3
"""Run the native README captures and compose their verified artifacts."""

import argparse
from importlib import import_module
import json
from pathlib import Path
import re
import subprocess
import sys
import time

CHECK_INTERVAL = 600
DEADLINE = 3 * 60 * 60
SCRIPTS = Path(__file__).resolve().parent


def gh(repository: str, *args: str) -> str:
    command = ["gh", *args]
    if args[0] != "api":
        command.extend(("--repo", repository))
    return subprocess.check_output(command, text=True, timeout=300).strip()


def dispatch(repository: str, workflow: str, **fields: str) -> str:
    args = [
        argument
        for key, value in fields.items()
        for argument in ("-f", f"inputs[{key}]={value}")
    ]
    reply = gh(
        repository,
        "api",
        "--method",
        "POST",
        "-H",
        "X-GitHub-Api-Version: 2026-03-10",
        f"repos/{repository}/actions/workflows/{workflow}/dispatches",
        "-f",
        "ref=main",
        *args,
    )
    run = json.loads(reply or "{}").get("workflow_run_id")
    if type(run) is not int or run <= 0:
        raise RuntimeError(f"No run ID returned for {workflow}")
    print(f"https://github.com/{repository}/actions/runs/{run}", flush=True)
    return str(run)


def wait_for_jobs(repository: str, run: str, jobs: set[str]) -> str:
    deadline = time.monotonic() + DEADLINE
    while True:
        report = json.loads(
            gh(repository, "run", "view", run, "--json", "headSha,status,jobs")
        )
        outcomes = {
            job["name"]: job["conclusion"]
            for job in report["jobs"]
            if job["name"] in jobs and job["status"] == "completed"
        }
        failures = {
            name: result
            for name, result in outcomes.items()
            if result != "success"
        }
        if failures or (
            report["status"] == "completed" and outcomes.keys() != jobs
        ):
            raise RuntimeError(
                f"Capture jobs failed or missing in run {run}: {outcomes}"
            )
        if outcomes.keys() == jobs:
            return str(report["headSha"])
        if time.monotonic() + CHECK_INTERVAL > deadline:
            raise TimeoutError(
                f"Timed out waiting for {sorted(jobs)} in run {run}"
            )
        time.sleep(CHECK_INTERVAL)


def download(repository: str, run: str, artifact: str, output: Path) -> Path:
    gh(
        repository,
        "run",
        "download",
        run,
        "--name",
        artifact,
        "--dir",
        str(output),
    )
    return output


def unique_directory(root: Path, pattern: str) -> Path:
    paths = [path for path in root.glob(pattern) if path.is_file()]
    if len(paths) != 1:
        raise ValueError(
            f"Expected one {pattern} in {root}, found {len(paths)}"
        )
    return paths[0].parent


def capture(repository: str, output: Path) -> None:
    output.mkdir(parents=True, exist_ok=False)
    producer = dispatch(repository, "ci.yml", readme_capture="true")
    source = wait_for_jobs(
        repository,
        producer,
        {"native - linux", "docker - android", "README capture"},
    )
    visual = dispatch(
        repository,
        "android-visual.yml",
        producer_run=producer,
        suite="readme",
    )
    wait_for_jobs(
        repository,
        visual,
        {"android - visual readme 360dp", "android - visual readme 412dp"},
    )
    linux = download(
        repository, producer, "linux-check-output", output / "linux"
    )
    desktop = unique_directory(linux, "**/readme-shots-*/receipt.json")
    android = {}
    for width in (360, 412):
        artifact = f"android-visual-{width}"
        directory = download(repository, visual, artifact, output / artifact)
        android[width] = unique_directory(
            directory, "**/readme-frames/manifest.json"
        )
    subprocess.run(
        [
            sys.executable,
            "-B",
            str(SCRIPTS / "compose-readme-captures.py"),
            "--source",
            source,
            "--desktop",
            str(desktop),
            "--android-360",
            str(android[360]),
            "--android-412",
            str(android[412]),
            "--output",
            str(output / "illustrations"),
        ],
        check=True,
        timeout=120,
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", required=True, help="GitHub OWNER/REPO")
    parser.add_argument(
        "--output", type=Path, default=Path("build/readme-capture")
    )
    args = parser.parse_args()
    if re.fullmatch(r"[a-zA-Z0-9_.-]+/[a-zA-Z0-9_.-]+", args.repo) is None:
        parser.error("--repo requires OWNER/REPO")
    if not (SCRIPTS / "compose-readme-captures.py").is_file():
        parser.error("The README compositor must be present in this checkout")
    try:
        webp = import_module("PIL.features").check("webp")
    except ImportError:
        webp = False
    if not webp:
        parser.error("README composition requires Pillow with WebP support")
    capture(args.repo, args.output)


if __name__ == "__main__":
    main()
