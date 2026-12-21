"""Start and observe the Desktop smoke fixture node."""

from __future__ import annotations

from collections.abc import Mapping
import json
import os
from pathlib import Path
from queue import Empty, Queue
import re
import socket
import subprocess
import sys
from threading import Thread
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from desktop_contracts import CaseRunner


def smoke_node(executable: Path) -> Path | None:
    configured = os.environ.get("DYAPP_SMOKE_NODE")
    if configured is not None:
        node = Path(configured)
        if not node.is_file():
            raise RuntimeError(
                f"Configured desktop smoke node is missing: {node}"
            )
        return node.resolve()
    name = "dyappd.exe" if sys.platform == "win32" else "dyappd"
    node = executable.with_name(name)
    return node.resolve() if node.is_file() else None


def start_smoke_node(
    node: Path, env: Mapping[str, str], seed: str, log: Path
) -> subprocess.Popen[bytes]:
    started = subprocess.Popen(
        [node],
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    )
    pipe = started.stdout
    assert pipe is not None
    host, port = seed.split(":")
    address = f"listening address=/ip4/{host}/tcp/{port}".encode()
    ready: Queue[bool] = Queue()

    def record_output() -> None:
        listening = False
        with pipe, log.open("ab") as out:
            for line in pipe:
                out.write(line)
                out.flush()
                plain = re.sub(rb"\x1b\[[0-9;]*m", b"", line).rstrip()
                if not listening and plain.endswith(address):
                    listening = True
                    ready.put(True)
        if not listening:
            ready.put(False)

    output = Thread(target=record_output, daemon=True)
    output.start()
    try:
        if ready.get(timeout=60):
            return started
        reason = "exited before its TCP listener was ready"
    except Empty:
        reason = "timed out waiting for its TCP listener"
    if started.poll() is None:
        started.kill()
    started.wait(timeout=10)
    output.join(timeout=10)
    details = log.read_text(errors="replace")[-4096:] if log.exists() else ""
    raise RuntimeError(f"dyappd {reason}:\n{details}")


def search_named_provider(case: CaseRunner, node: Path, profile: str) -> None:
    """A named entry answers Search without a configured external address."""
    storage = Path(profile)
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        seed = f"127.0.0.1:{probe.getsockname()[1]}"
    env = dict(
        os.environ,
        DYAPPD_LISTEN=json.dumps([seed]),
        DYAPPD_EXTERNAL="[]",
        DYAPPD_SEEDS="[]",
        DYAPPD_STORAGE_DIR=str(storage / "named-search-node"),
        DYAPPD_ROLES='["store", "search"]',
        DYAPPD_NETWORK_NAME="search-fixture",
        DYAPPD_NETWORK_ID_POW_BITS="8",
        DYAPPD_SEARCH_MIN_PROFILE_POW_BITS="4",
    )
    subprocess.run(
        [node, "keygen"],
        env=env,
        check=True,
        stdout=subprocess.DEVNULL,
        timeout=600,
    )
    server = start_smoke_node(
        node, env, seed, storage / "named-search-node.log"
    )
    try:
        flags = ["--ui-test-file"]
        peer = case(
            "search-named-connect",
            [*flags, f"--ui-test-step=wizard-connect-named:{seed}"],
            profile,
        )
        if peer is None:
            raise RuntimeError("Named network setup returned no identity")
        for step in ("profile-publish", "search-named"):
            reopened = case(
                f"named-{step}",
                [*flags, f"--ui-test-step={step}"],
                profile,
                timeout=180,
            )
            if reopened != peer:
                raise RuntimeError(f"{step} changed the active identity")
    finally:
        server.terminate()
        server.wait(timeout=30)
