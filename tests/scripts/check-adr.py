"""Practice A5: commits that trigger an ADR name one in an `ADR:` trailer.

Triggers, per commit after ADR_BASE (the push or PR base, by default
origin/main for a local run before a push):
- a new crate: an added Cargo.toml with [package];
- a new direct dependency: a new name in a Cargo.toml dependency table (path
  dependencies on our own crates and `workspace = true` reuses excepted) or a
  new Gradle coordinate;
- a wire-format change: any change to proto/*.proto;
- a storage-schema change: an added or removed SQL schema line in Rust code.

An `ADR:` trailer may name a decision file or a Markdown section under docs/.
The target must exist in the triggering commit. A routine change
that records no decision says why instead: `ADR: none — <reason>`.
"""

from __future__ import annotations

import argparse
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
import tomllib
from markdown_anchors import anchors

TRAILER = re.compile(r"^ADR: (docs/decisions/\d{4}-[\w.-]+\.md)$", re.M)
NONE = re.compile(r"^ADR: none [—-] \S.{9,}$", re.M)
GRADLE = re.compile(
    r"^\s*\w*[iI]mplementation\s*\(?\s*(?:platform\()?\s*"
    r"""['"]([\w.-]+:[\w.-]+)""",
    re.M,
)
SCHEMA = re.compile(
    r"\b(?:CREATE|ALTER|DROP) (?:TABLE|INDEX)\b"
    r"|PRAGMA user_version|`\w+` (?:BLOB|INTEGER|TEXT|REAL)\b"
)
GIT = ["git", "-c", "safe.directory=*"]
WATCHED = ("Cargo.toml", ".gradle", ".kts", ".proto", ".rs")
# Approved development-only parser inputs do not change app architecture.
TOOLING = {
    "tools/rust-functions/Cargo.toml": {
        "proc-macro2",
        "quote",
        "serde_json",
        "syn",
    }
}


def dependencies(text: str) -> set[str]:
    """Names in every dependency table of a Cargo.toml but path and
    workspace ones."""
    data = tomllib.loads(text) if text else {}
    tables = [
        data,
        data.get("workspace", {}),
        *data.get("target", {}).values(),
    ]
    specs = [
        (name, spec if isinstance(spec, dict) else {})
        for table in tables
        for kind in ("dependencies", "dev-dependencies", "build-dependencies")
        for name, spec in table.get(kind, {}).items()
    ]
    return {
        name
        for name, spec in specs
        if "path" not in spec and not spec.get("workspace")
    }


def triggers(path: str, old: str, new: str, diff: str) -> list[str]:
    """Why a change of `path` from `old` to `new` text needs an ADR."""
    name = PurePosixPath(path)
    found = []
    if name.name == "Cargo.toml":
        exempt = TOOLING.get(path, set())
        if not old and "[package]" in new and path not in TOOLING:
            found.append(f"new crate {path}")
        found += [
            f"new dependency {dep} in {path}"
            for dep in sorted(dependencies(new) - dependencies(old) - exempt)
        ]
    elif name.suffix in (".gradle", ".kts"):
        found += [
            f"new dependency {dep} in {path}"
            for dep in sorted(
                set(GRADLE.findall(new)) - set(GRADLE.findall(old))
            )
        ]
    elif name.match("proto/*.proto"):
        found.append(f"wire format {path}")
    elif name.suffix == ".rs" and any(
        line[:1] in "+-" and SCHEMA.search(line)
        for line in diff.splitlines()
        if not line.startswith(("+++", "---"))
    ):
        found.append(f"storage schema {path}")
    return found


def show(sha: str, path: str) -> str:
    result = subprocess.run(
        GIT + ["show", f"{sha}:{path}"], capture_output=True, check=False
    )
    return (
        result.stdout.decode(errors="replace")
        if result.returncode == 0
        else ""
    )


def commit_errors(sha: "str") -> "list[str]":
    message = subprocess.check_output(
        GIT + ["log", "-1", "--format=%B", sha], text=True
    )
    paths = subprocess.check_output(
        GIT
        + ["diff-tree", "--root", "--no-commit-id", "-r", "--name-only", sha],
        text=True,
    ).split()
    return change_errors(message, sha, f"{sha}^", paths, [f"{sha}^!"])


def staged_errors(message: str) -> list[str]:
    diff_args = ["--cached", "HEAD"]
    paths = subprocess.check_output(
        GIT + ["diff", "--name-only", *diff_args], text=True
    ).split()
    return change_errors(message, "", "HEAD", paths, diff_args)


def change_errors(
    message: str,
    target: str,
    parent: str,
    paths: list[str],
    diff_args: list[str],
) -> list[str]:
    found = []
    for path in paths:
        if not path.endswith(WATCHED):
            continue
        diff = (
            subprocess.check_output(
                GIT + ["diff", "-U0", *diff_args, "--", path], text=True
            )
            if path.endswith(".rs")
            else ""
        )
        found += triggers(path, show(parent, path), show(target, path), diff)
    reason = trailer_error(message, target) if found else None
    label = target[:12] or "staged change"
    return [f"{label} {reason}: " + "; ".join(found)] if reason else []


def trailer_error(message: str, sha: str) -> str | None:
    """Why the ADR trailer of a triggering commit is not accepted, or None."""
    if NONE.search(message):
        return None
    target = re.search(
        r"^ADR: (docs/(?:[\w.-]+/)*[\w.-]+\.md)#([^\s#]+)$", message, re.M
    )
    if target:
        path, anchor = target.groups()
        if ".." in PurePosixPath(path).parts:
            return "names a missing decision document"
        document = show(sha, path)
        if not document:
            return "names a missing decision document"
        return (
            None
            if anchor in anchors(document)
            else "names a missing decision anchor"
        )
    adr = TRAILER.search(message)
    if adr and show(sha, adr.group(1)):
        return None
    return "names a missing ADR" if adr else "has no ADR: trailer"


def base() -> "str":
    """ADR_BASE, or origin/main for a new branch or a forced push."""
    base = os.environ.get("ADR_BASE") or "origin/main"
    if subprocess.run(
        GIT + ["cat-file", "-e", base + "^{commit}"], stderr=subprocess.DEVNULL
    ).returncode:
        base = "origin/main"
    return base


if __name__ == "__main__":
    from check_wrapper import wrap

    wrap("adr")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--message-file", type=Path)
    args = parser.parse_args()
    if args.message_file:
        errors = staged_errors(args.message_file.read_text())
        scope = "staged change"
    else:
        shas = subprocess.check_output(
            GIT + ["rev-list", "--no-merges", "--reverse", base() + "..HEAD"],
            text=True,
        ).split()
        errors = [error for sha in shas for error in commit_errors(sha)]
        scope = f"{len(shas)} commits"
    if errors:
        errors.insert(0, "ADR triggers (docs/decisions/README.md#triggers):")
        raise ValueError("\n".join(errors))
    print(f"{scope}: every ADR trigger names an ADR")
