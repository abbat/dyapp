#!/usr/bin/env python3
"""Validate release readiness and verify every publication.

Usage:
  release-checklist.py candidate TAG [--json PATH] [--markdown PATH]
  release-checklist.py preflight TAG [--json PATH] [--markdown PATH]
  release-checklist.py attest TAG RELEASE_DIRECTORY IMAGE_DIGEST

Candidate optionally checks CI and a rehearsal before tagging. Tagged preflight
checks local release metadata and requires HEAD to match the tag. Attest checks
local release files and an OCI image before the GitHub Release is created.
"""

from __future__ import annotations

import argparse
import csv
import importlib.util
import io
import json
import re
import subprocess
import sys
import tomllib
import types
import typing
from collections.abc import Callable, Mapping, Sequence
from pathlib import Path

if typing.TYPE_CHECKING:
    import release_contracts as rc

ROOT = Path(__file__).resolve().parents[2]
REPO = "abbat/dyapp"
SIGNER = "abbat/dyapp/.github/workflows/release.yml"
SEMVER = re.compile(r"v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\Z")
REQUIRED_CHECKS = {
    "required",
    "codeql - rust",
    "codeql - python",
    "codeql - actions",
    "codeql - javascript-typescript",
    "codeql - kotlin",
    "codeql - swift",
    "audit",
    "sbom",
    "flake8",
    "commit-batches",
}
REHEARSAL_ARTIFACTS = (
    "android-release-rehearsal-startup",
    "android-release-unsigned",
    "apple-ios-unsigned",
    "apple-macos-unsigned",
    "apple-rehearsal-checksums",
    "dyappd-release-qa",
    "linux-client-release",
    "release-readme",
    "release-rehearsal-sboms",
    "windows-rehearsal-checksums",
    "windows-release-zip",
)
Runner = Callable[[Sequence[str]], bytes]


def load_module(script: str) -> types.ModuleType:
    name = Path(script).stem.replace("-", "_")
    spec = importlib.util.spec_from_file_location(
        name, ROOT / "tools/scripts" / script
    )
    assert spec is not None and spec.loader is not None, (
        "Python source loader is unavailable"
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


CANDIDATES = typing.cast(
    "rc.CandidateModule", load_module("release-candidates.py")
)


def command(args: Sequence[str]) -> bytes:
    try:
        return subprocess.run(
            args, check=True, capture_output=True, timeout=120
        ).stdout
    except (
        OSError,
        subprocess.CalledProcessError,
        subprocess.TimeoutExpired,
    ) as error:
        raise ValueError(f"command failed: {args[0]}") from error


def text(data: bytes) -> str:
    return data.decode("utf-8")


def stable_tag(tag: str) -> str:
    CANDIDATES.stable_tag(tag)
    return tag[1:]


def cargo_version(path: Path) -> str:
    with path.open("rb") as source:
        data: object = tomllib.load(source)
    if not isinstance(data, dict):
        raise TypeError(f"invalid Cargo manifest: {path}")
    package = data.get("package")
    if package is None and isinstance(data.get("workspace"), dict):
        package = data["workspace"].get("package")
    if not isinstance(package, dict) or not isinstance(
        package.get("version"), str
    ):
        raise TypeError(f"release version missing: {path}")
    return typing.cast(str, package["version"])


def one_match(path: Path, pattern: str) -> str:
    found = re.findall(pattern, path.read_text(), re.MULTILINE)
    if len(found) != 1:
        raise ValueError(f"release version is ambiguous: {path}")
    return typing.cast(str, found[0])


def manifest_versions(root: Path) -> dict[str, str]:
    files = (
        "Cargo.toml",
        "clients/linux/Cargo.toml",
        "clients/macos/Cargo.toml",
        "clients/windows/Cargo.toml",
    )
    result = {name: cargo_version(root / name) for name in files}
    result["clients/android/app/build.gradle"] = one_match(
        root / "clients/android/app/build.gradle",
        r'^\s*versionName "([^"]+)"',
    )
    result["clients/ios/project.yml"] = one_match(
        root / "clients/ios/project.yml",
        r'^\s*MARKETING_VERSION: "([^"]+)"',
    )
    return result


def check_versions(root: Path, tag: str) -> dict[str, str]:
    version = stable_tag(tag)
    versions = manifest_versions(root)
    wrong = {
        name: value for name, value in versions.items() if value != version
    }
    if wrong:
        raise ValueError(f"release manifest versions differ: {wrong}")
    headings = re.findall(
        r"^## (0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\s*$",
        (root / "CHANGELOG.md").read_text(),
        re.MULTILINE,
    )
    entries = [groups for groups in headings if ".".join(groups) == version]
    if len(entries) != 1:
        raise ValueError("changelog must have one entry for the release")
    return versions


def latest_checks(payload: object) -> dict[str, str]:
    if not isinstance(payload, dict) or not isinstance(
        payload.get("check_runs"), list
    ):
        raise TypeError("invalid check-runs response")
    total = payload.get("total_count")
    runs = payload["check_runs"]
    if type(total) is not int or total != len(runs) or total > 100:
        raise ValueError("check-runs response is incomplete")
    latest: dict[str, tuple[int, str]] = {}
    for item in runs:
        if not isinstance(item, dict):
            raise TypeError("invalid check run")
        identity = item.get("id")
        name = item.get("name")
        status = item.get("status")
        conclusion = item.get("conclusion")
        if (
            type(identity) is not int
            or not isinstance(name, str)
            or not isinstance(status, str)
            or not (conclusion is None or isinstance(conclusion, str))
        ):
            raise ValueError("invalid check run metadata")
        verdict = conclusion if status == "completed" else status
        if name not in latest or identity > latest[name][0]:
            latest[name] = (identity, str(verdict))
    return {name: verdict for name, (_, verdict) in latest.items()}


def require_checks(checks: Mapping[str, str]) -> None:
    bad = {
        name: checks.get(name, "missing")
        for name in sorted(REQUIRED_CHECKS)
        if checks.get(name) != "success"
    }
    if bad:
        raise ValueError(f"required checks are not green: {bad}")


def rehearsal(payload: object, commit: str) -> int:
    if not isinstance(payload, dict) or not isinstance(
        payload.get("workflow_runs"), list
    ):
        raise TypeError("invalid rehearsal response")
    for item in payload["workflow_runs"]:
        if not isinstance(item, dict):
            raise TypeError("invalid rehearsal run")
        if (
            item.get("head_sha") == commit
            and item.get("event") == "workflow_dispatch"
            and item.get("status") == "completed"
            and item.get("conclusion") == "success"
            and type(item.get("id")) is int
        ):
            return typing.cast(int, item["id"])
    raise ValueError("no successful release dry-run on the selected commit")


def rehearsal_artifacts(run_id: int, run: Runner) -> dict[str, int]:
    endpoint = f"repos/{REPO}/actions/runs/{run_id}/artifacts"
    artifacts = {}
    for name in REHEARSAL_ARTIFACTS:
        response = json.loads(run(["gh", "api", f"{endpoint}?name={name}"]))
        if not isinstance(response, dict):
            raise TypeError("invalid rehearsal artifact response")
        rows = response.get("artifacts")
        if (
            not isinstance(rows, list)
            or response.get("total_count") != 1
            or len(rows) != 1
        ):
            raise ValueError(
                f"release dry-run {run_id} must have one {name} artifact"
            )
        artifact = rows[0]
        if (
            not isinstance(artifact, dict)
            or artifact.get("name") != name
            or artifact.get("expired") is not False
            or type(artifact.get("id")) is not int
            or type(artifact.get("size_in_bytes")) is not int
            or artifact["size_in_bytes"] <= 0
        ):
            raise ValueError(
                f"release dry-run {run_id} has an unusable {name} artifact"
            )
        artifacts[name] = artifact["id"]
    return artifacts


def previous_tag(tag: str, commit: str, run: Runner) -> str | None:
    stable_tag(tag)
    listed = text(
        run(
            [
                "git",
                "tag",
                "--merged",
                commit,
                "--sort=-version:refname",
                "--list",
                "v*.*.*",
            ]
        )
    )
    candidates = [
        item for item in listed.splitlines() if SEMVER.fullmatch(item)
    ]
    return next((item for item in candidates if item != tag), None)


def escape_hatches(history: str) -> list[str]:
    result = []
    in_baselines = False
    for line in history.splitlines():
        trailer = re.match(
            r"^(Large-Change|Size-Increase|Docs-Unchanged|"
            r"Quorum: not-needed)\s*:?\s*(.*)",
            line,
        )
        if (
            trailer
            and line != "Quorum: not-needed"
            or line == "Quorum: not-needed"
        ):
            result.append(line)
        if line.startswith("+++ b/"):
            in_baselines = line == "+++ b/tests/scripts/baselines.toml"
        if not line.startswith("+") or line.startswith("+++"):
            continue
        added = line[1:]
        if re.match(r"\s*#\[mutants::skip\b", added):
            result.append("mutants::skip")
        if re.match(r"\s*(?://|#).*gitleaks:allow\b", added):
            result.append("gitleaks:allow")
        if in_baselines and re.search(
            r"=\s*[\"']?\d{4}-\d{2}-\d{2}[\"']?\s*$", added
        ):
            result.append(f"flaky quarantine: {added.strip()}")
    return result


def accepted_risks(matrix: str, controls: str) -> list[str]:
    result = []
    for row in csv.DictReader(io.StringIO(matrix)):
        status = (row.get("status") or "").strip().lower()
        evidence = (row.get("evidence") or "").strip()
        if not status or not evidence:
            raise ValueError("threat matrix row is incomplete")
        if status == "accepted":
            result.append(
                f"C1 {row['component']} {row['category']}: {evidence}"
            )
    for row in csv.DictReader(io.StringIO(controls)):
        status = (row.get("status") or "").strip().lower()
        if status not in {
            "mitigated",
            "accepted",
            "open",
            "not-applicable",
            "not_applicable",
            "not applicable",
            "out-of-profile",
        }:
            raise ValueError(f"control has no valid status: {row.get('id')}")
        if status == "accepted":
            evidence = (row.get("evidence") or "").strip()
            if not evidence:
                raise ValueError(
                    f"accepted control has no evidence: {row['id']}"
                )
            result.append(f"C2 {row['id']}: {evidence}")
    return result


def verification_args(subject: str, tag: str, commit: str) -> list[str]:
    stable_tag(tag)
    if not CANDIDATES.SHA.fullmatch(commit):
        raise ValueError("invalid release commit")
    return [
        "gh",
        "attestation",
        "verify",
        subject,
        "--repo",
        REPO,
        "--signer-workflow",
        SIGNER,
        "--source-ref",
        f"refs/tags/{tag}",
        "--source-digest",
        commit,
        "--deny-self-hosted-runners",
        "--format",
        "json",
    ]


def verified_payload(payload: bytes) -> None:
    value: object = json.loads(
        payload, object_pairs_hook=CANDIDATES.unique_object
    )
    if not isinstance(value, list) or not any(
        isinstance(item, dict) and item.get("verificationResult")
        for item in value
    ):
        raise ValueError("no verified attestation")


def verify_attestation(
    subject: str, tag: str, commit: str, run: Runner
) -> None:
    verified_payload(run(verification_args(subject, tag, commit)))


def release_names(version: str) -> set[str]:
    return {
        f"dyappd_{version}_amd64.deb",
        f"dyappd-{version}-x86_64-linux-gnu.tar.gz",
        f"dyappd-{version}.spdx.json",
        f"dyapp_{version}_amd64.deb",
        f"dyapp-{version}-x86_64-linux-gnu.tar.gz",
        f"dyapp-{version}.spdx.json",
        f"dyapp-{version}-windows.spdx.json",
        f"dyapp-{version}-macos.spdx.json",
        f"dyapp-{version}-ios.spdx.json",
        f"dyapp-{version}-android.spdx.json",
        f"dyapp-{version}-x86_64-windows.zip",
        f"dyapp-{version}-android.apk",
        f"dyapp-{version}-arm64-ios-unsigned.ipa",
        f"dyapp-{version}-universal-macos-unsigned.zip",
        "dyapp-readme-chat-en.webp",
        "dyapp-readme-chat-ru.webp",
        "dyapp-readme-search-en.webp",
        "dyapp-readme-search-ru.webp",
        "dyapp-readme-manifest.json",
        "SHA256SUMS",
    }


def attest(
    tag: str, directory: Path, image: str, run: Runner = command
) -> list[str]:
    version = stable_tag(tag)
    if not re.fullmatch(r"ghcr\.io/abbat/dyappd@sha256:[0-9a-f]{64}", image):
        raise ValueError("invalid release image digest")
    expected = release_names(version)
    actual = {path.name for path in directory.iterdir()}
    if actual != expected:
        raise ValueError(
            "release inventory mismatch: "
            f"missing={sorted(expected - actual)}, "
            f"unexpected={sorted(actual - expected)}"
        )
    commit = text(run(["git", "rev-parse", "HEAD"])).strip()
    tagged = text(
        run(["git", "rev-parse", f"refs/tags/{tag}^{{commit}}"])
    ).strip()
    if not CANDIDATES.SHA.fullmatch(commit) or commit != tagged:
        raise ValueError("checkout does not match the release tag")
    for name in sorted(expected):
        path = directory / name
        if not path.is_file():
            raise ValueError(f"release asset is not a file: {name}")
        verify_attestation(str(path), tag, commit, run)
    verify_attestation(f"oci://{image}", tag, commit, run)
    return sorted(expected)


def preflight(
    tag: str,
    root: Path = ROOT,
    run: Runner = command,
    *,
    candidate: bool = False,
) -> dict[str, object]:
    stable_tag(tag)
    commit = text(run(["git", "rev-parse", "HEAD"])).strip()
    if not CANDIDATES.SHA.fullmatch(commit):
        raise ValueError("invalid checkout commit")
    if not candidate:
        tagged = text(
            run(["git", "rev-parse", f"refs/tags/{tag}^{{commit}}"])
        ).strip()
        if commit != tagged:
            raise ValueError("checkout does not match the release tag")
    if run(["git", "status", "--porcelain=v1", "--untracked-files=no"]):
        raise ValueError("release checkout has uncommitted tracked changes")
    versions = check_versions(root, tag)
    previous = previous_tag(tag, commit, run)
    revision = f"{previous}..{commit}" if previous else commit
    history = text(
        run(
            [
                "git",
                "log",
                "--no-merges",
                "--patch",
                "--unified=0",
                "--format=%H%x00%B%x00",
                revision,
            ]
        )
    )
    risks = accepted_risks(
        (root / "docs/security/threat-matrix.csv").read_text(),
        (root / "docs/security/controls.csv").read_text(),
    )
    return {
        "schema": 1,
        "tag": tag,
        "commit": commit,
        "previous": previous,
        "versions": versions,
        "escape_hatches": escape_hatches(history),
        "accepted_risks": risks,
    } | (candidate_evidence(commit, run) if candidate else {})


def candidate_evidence(commit: str, run: Runner) -> dict[str, object]:
    response = run(
        [
            "gh",
            "api",
            f"repos/{REPO}/commits/{commit}/check-runs?per_page=100",
        ]
    )
    checks = latest_checks(json.loads(response))
    require_checks(checks)
    endpoint = (
        f"repos/{REPO}/actions/workflows/release.yml/runs"
        f"?event=workflow_dispatch&head_sha={commit}&status=completed"
        "&per_page=100"
    )
    rehearsal_id = rehearsal(json.loads(run(["gh", "api", endpoint])), commit)
    return {
        "checks": {name: checks[name] for name in sorted(REQUIRED_CHECKS)},
        "rehearsal_run": rehearsal_id,
        "rehearsal_artifacts": rehearsal_artifacts(rehearsal_id, run),
    }


def markdown(report: Mapping[str, object]) -> str:
    lines = [
        f"# Release {report['tag']}",
        "",
        f"Commit: `{report['commit']}`",
        f"Previous release: `{report['previous'] or 'none'}`",
    ]
    if "rehearsal_run" in report:
        lines.extend(candidate_markdown(report))
    for title, key in (
        ("Escape hatches", "escape_hatches"),
        ("Accepted risks requiring approval", "accepted_risks"),
    ):
        lines.extend(["", f"## {title}", ""])
        entries = typing.cast(list[str], report[key])
        lines.extend(
            f"- {item}" for item in entries
        ) if entries else lines.append("- None")
    lines.append("")
    return "\n".join(lines)


def candidate_markdown(report: Mapping[str, object]) -> list[str]:
    lines = [
        f"Successful dry-run: `{report['rehearsal_run']}`",
        "",
        "## Rehearsal artifacts",
        "",
    ]
    artifacts = typing.cast(Mapping[str, int], report["rehearsal_artifacts"])
    rehearsal_url = (
        f"https://github.com/{REPO}/actions/runs/{report['rehearsal_run']}"
    )
    for name, artifact_id in artifacts.items():
        url = f"{rehearsal_url}/artifacts/{artifact_id}"
        lines.append(f"- [{name}]({url})")
    lines.extend(["", "## Required checks", ""])
    checks = typing.cast(Mapping[str, str], report["checks"])
    lines.extend(f"- {name}: {verdict}" for name, verdict in checks.items())
    return lines


def main(argv: Sequence[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    for stage in ("candidate", "preflight"):
        before = commands.add_parser(stage)
        before.add_argument("tag")
        before.add_argument(
            "--json", type=Path, default=Path(f"build/release-{stage}.json")
        )
        before.add_argument(
            "--markdown", type=Path, default=Path(f"build/release-{stage}.md")
        )
    after = commands.add_parser("attest")
    after.add_argument("tag")
    after.add_argument("directory", type=Path)
    after.add_argument("image")
    args = parser.parse_args(argv)
    try:
        if args.command in {"candidate", "preflight"}:
            report = preflight(args.tag, candidate=args.command == "candidate")
            args.json.parent.mkdir(parents=True, exist_ok=True)
            args.markdown.parent.mkdir(parents=True, exist_ok=True)
            args.json.write_text(
                json.dumps(report, indent=2, sort_keys=True) + "\n"
            )
            args.markdown.write_text(markdown(report))
            print(f"Release {args.command} passed: {args.markdown}")
        else:
            names = attest(args.tag, args.directory, args.image)
            print(f"Verified {len(names)} release files and {args.image}")
    except (
        OSError,
        ValueError,
        TypeError,
        KeyError,
        json.JSONDecodeError,
    ) as error:
        print(f"release checklist failed: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
