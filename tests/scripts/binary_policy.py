"""Reject new opaque Git blobs using staged or committed bytes."""

import codecs
import os
from pathlib import Path
import re
import subprocess
from collections.abc import Iterator
from tempfile import TemporaryDirectory
from typing import IO

Blob = tuple[bytes, bytes]
LFS_HEADER = b"version https://git-lfs.github.com/spec/v1"
CONTROL_BYTES = re.compile(rb"[\x00-\x08\x0b\x0e-\x1f\x7f]")


def git_environment() -> dict[str, str]:
    return dict(os.environ, GIT_ALLOW_PROTOCOL="", GIT_NO_LAZY_FETCH="1")


def git(
    *args: str | bytes,
    data: bytes | None = None,
    index: Path | None = None,
) -> bytes:
    environment = git_environment()
    if index is not None:
        environment["GIT_INDEX_FILE"] = str(index)
    return subprocess.run(
        ("git", *args),
        input=data,
        capture_output=True,
        check=True,
        env=environment,
    ).stdout


def raw_blobs(*args: str) -> Iterator[Blob]:
    changes = git(
        *args,
        "--raw",
        "--no-abbrev",
        "--no-renames",
        "-z",
        "--diff-filter=AMT",
        "--",
    ).split(b"\0")
    for metadata, path in zip(changes[:-1:2], changes[1:-1:2], strict=True):
        _, mode, before, after, _ = metadata.split()
        if mode in {b"100644", b"100755"} and before != after:
            yield path, after


def is_opaque(stream: IO[bytes]) -> bool:
    decoder = codecs.getincrementaldecoder("utf-8")()
    chunk = stream.read(65536)
    if chunk.startswith(LFS_HEADER + b"\n") or chunk.startswith(
        LFS_HEADER + b"\r\n"
    ):
        return True
    try:
        while chunk:
            if CONTROL_BYTES.search(chunk):
                return True
            decoder.decode(chunk)
            chunk = stream.read(65536)
        decoder.decode(b"", final=True)
    except UnicodeDecodeError:
        return True
    return False


def blob_is_opaque(blob: bytes) -> bool:
    with subprocess.Popen(
        ("git", "cat-file", "blob", blob),
        stdout=subprocess.PIPE,
        env=git_environment(),
    ) as process:
        assert process.stdout is not None
        opaque = is_opaque(process.stdout)
        process.stdout.close()
        if process.wait() and not opaque:
            raise ValueError(f"could not read Git blob {blob.decode('ascii')}")
    return opaque


def binary_paths(trusted: str | None, paths: set[bytes]) -> set[bytes]:
    if trusted is None or not paths:
        return set()
    build = Path("build").resolve()
    build.mkdir(exist_ok=True)
    with TemporaryDirectory(prefix="binary-policy-", dir=build) as scratch:
        index = Path(scratch) / "index"
        git("read-tree", trusted, index=index)
        result = git(
            "-c",
            f"core.attributesFile={os.devnull}",
            "check-attr",
            "--cached",
            "--stdin",
            "-z",
            "diff",
            data=b"\0".join(sorted(paths)) + b"\0",
            index=index,
        ).split(b"\0")[:-1]
    return {
        path
        for path, _, value in zip(
            result[::3], result[1::3], result[2::3], strict=True
        )
        if value == b"unset"
    }


def failures(blobs: set[Blob], trusted: str | None) -> list[str]:
    marked = binary_paths(trusted, {path for path, _ in blobs})
    checked: dict[bytes, bool] = {}
    rejected = []
    for path, blob in sorted(blobs):
        if path not in marked and blob not in checked:
            checked[blob] = blob_is_opaque(blob)
        if path in marked or checked[blob]:
            oid = blob.decode("ascii")
            rejected.append(
                f"Unverified binary blob {oid}: {os.fsdecode(path)!r}"
            )
    return rejected


def local_tree(trusted: str) -> str | None:
    # An unconfigured target falls back to the last commit. An initial
    # commit has no previously committed attributes to consult.
    for ref in (trusted, "HEAD"):
        try:
            tree = git(
                "rev-parse", "--verify", "--end-of-options", ref + "^{tree}"
            )
            return tree.decode("ascii").strip()
        except subprocess.CalledProcessError:
            continue
    return None


def staged_failures(trusted: str) -> list[str]:
    blobs = set(raw_blobs("diff", "--cached"))
    return failures(blobs, local_tree(trusted))


def history_failures(base: str, head: str) -> list[str]:
    introduced: set[Blob] = set()
    for line in git("rev-list", "--parents", f"{base}..{head}").splitlines():
        commit, *parents = line.decode("ascii").split()
        if not parents:
            introduced.update(
                raw_blobs(
                    "diff-tree", "-r", "--root", "--no-commit-id", commit
                )
            )
            continue
        differences = (
            set(raw_blobs("diff", parent, commit)) for parent in parents
        )
        added = next(differences)
        for against_parent in differences:
            added.intersection_update(against_parent)
        introduced.update(added)
    return failures(introduced, base)
