#!/usr/bin/env python3
"""Stage the exact README bundle from its attested visual workflow."""

import argparse
from importlib import import_module
import json
from pathlib import Path
import re
import shutil
import subprocess

COMPOSER = import_module("compose-readme-captures")
WORKFLOW = ".github/workflows/android-visual.yml"
JOB = "README - verify and attest the composed bundle"
ARTIFACT = "readme-release-bundle"


def gh(*args: str) -> str:
    return subprocess.check_output(["gh", *args], text=True, timeout=180)


def select_run(repository: str, source: str) -> str:
    response = gh(
        "api",
        f"repos/{repository}/actions/workflows/android-visual.yml/runs"
        "?branch=main&event=workflow_dispatch&status=success"
        f"&head_sha={source}&per_page=100",
    )
    for run in json.loads(response)["workflow_runs"]:
        if (
            run["event"] != "workflow_dispatch"
            or run["head_branch"] != "main"
            or run["head_sha"] != source
            or run["path"] != WORKFLOW
            or run["status"] != "completed"
            or run["conclusion"] != "success"
            or run["head_repository"]["full_name"] != repository
        ):
            continue
        run_id = str(run["id"])
        jobs = json.loads(
            gh("run", "view", run_id, "--repo", repository, "--json", "jobs")
        )
        outcomes = [
            job["conclusion"] for job in jobs["jobs"] if job["name"] == JOB
        ]
        if outcomes == ["success"]:
            return run_id
    raise ValueError(
        f"No successful exact README bundle producer on main at {source}"
    )


def stage_bundle(
    repository: str, source: str, directory: Path, output: Path
) -> None:
    if re.fullmatch(r"[a-f0-9]{40}", source) is None:
        raise ValueError("Expected an exact commit SHA")
    run = select_run(repository, source)
    gh(
        "run",
        "download",
        run,
        "--repo",
        repository,
        "--name",
        ARTIFACT,
        "--dir",
        str(directory),
    )
    COMPOSER.verify_illustrations(source, directory)
    members = sorted(directory.iterdir())
    for path in members:
        gh(
            "attestation",
            "verify",
            str(path),
            "--repo",
            repository,
            "--signer-workflow",
            f"{repository}/{WORKFLOW}",
            "--source-ref",
            "refs/heads/main",
            "--source-digest",
            source,
            "--deny-self-hosted-runners",
        )
    output.mkdir(parents=True, exist_ok=False)
    for path in members:
        shutil.copyfile(path, output / f"dyapp-readme-{path.name}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", required=True)
    parser.add_argument("--source", required=True)
    parser.add_argument("--download", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    stage_bundle(args.repo, args.source, args.download, args.output)


if __name__ == "__main__":
    main()
