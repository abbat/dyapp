"""Start and observe the Desktop smoke fixture node."""

from collections.abc import Mapping
import os
from pathlib import Path
from queue import Empty, Queue
import re
import subprocess
import sys
from threading import Thread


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
