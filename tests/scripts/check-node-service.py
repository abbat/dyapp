#!/usr/bin/env python3
"""Keep the bootstrap application service libp2p-only."""

import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "rust/bootstrap/src"
MANIFEST = ROOT / "rust/bootstrap/Cargo.toml"
CONTRACT = (
    "docs/architecture/p2p-networking.md#why-the-node-protocol-uses-libp2p"
)
OPERATIONAL_LISTENER = ROOT / "rust/bootstrap/src/metrics/listener.rs"
WEB_CRATES = {
    "actix-web",
    "axum",
    "http",
    "http-body",
    "http-body-util",
    "httparse",
    "hyper",
    "poem",
    "reqwest",
    "rocket",
    "tiny_http",
    "tonic",
    "warp",
}
FORBIDDEN = re.compile(
    r"\b(?:TcpListener|axum|tonic|warp|actix_web|hyper|rocket|poem|tiny_http"
    r"|reqwest)\b"
)
IGNORED = re.compile(
    r'"(?:\\.|[^"\\])*"|r(?P<hashes>#{0,255})".*?"(?P=hashes)'
    r"|//[^\n]*|/\*.*?\*/",
    re.DOTALL,
)


def source_files() -> list[Path]:
    return [
        path
        for path in SOURCE.rglob("*.rs")
        if path != OPERATIONAL_LISTENER
        and "tests" not in path.parts
        and path.name != "tests.rs"
        and not path.name.endswith("_tests.rs")
    ]


def findings(path: Path, text: str) -> list[str]:
    visible = IGNORED.sub(lambda match: " " * len(match.group()), text)
    return [
        f"{path.relative_to(ROOT)}:"
        f"{text.count(chr(10), 0, match.start()) + 1}: "
        f"parallel REST/gRPC service boundary violation: {match.group()}; "
        f"use libp2p or a documented operational exception ({CONTRACT})"
        for match in FORBIDDEN.finditer(visible)
    ]


def manifest_findings(text: str) -> list[str]:
    data = tomllib.loads(text)
    tables = [data.get("dependencies", {})]
    tables += [
        target.get("dependencies", {})
        for target in data.get("target", {}).values()
    ]
    return [
        f"rust/bootstrap/Cargo.toml: parallel REST/gRPC dependency `{name}`; "
        f"use libp2p ({CONTRACT})"
        for name in sorted(
            WEB_CRATES.intersection(*(table.keys() for table in tables))
        )
    ]


def main() -> int:
    errors = manifest_findings(MANIFEST.read_text())
    errors += [
        error
        for path in source_files()
        for error in findings(path, path.read_text())
    ]
    for error in errors:
        print(error)
    if errors:
        return 1
    print("OK node-service")
    return 0


if __name__ == "__main__":
    sys.exit(main())
