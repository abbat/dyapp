"""Wait for the Apple CI daemon's own TCP listener announcement."""

from collections.abc import Iterator, Mapping
from contextlib import contextmanager
from pathlib import Path
from queue import Empty, Queue
import re
import subprocess
from threading import Thread
from typing import BinaryIO


def record_output(
    pipe: BinaryIO, log: BinaryIO, address: str, ready: Queue[bool]
) -> None:
    marker = f"listening address={address}".encode()
    announced = False
    try:
        for line in pipe:
            log.write(line)
            log.flush()
            plain = re.sub(rb"\x1b\[[0-9;]*m", b"", line).rstrip()
            if not announced and plain.endswith(marker):
                announced = True
                ready.put(True)
    finally:
        if not announced:
            ready.put(False)


@contextmanager
def node_listener(
    node: str, env: Mapping[str, str], path: Path, address: str
) -> Iterator[subprocess.Popen[bytes]]:
    ready: Queue[bool] = Queue()
    with (
        path.open("wb") as log,
        subprocess.Popen(
            [node], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT
        ) as server,
    ):
        pipe = server.stdout
        assert pipe is not None
        output = Thread(
            target=record_output, args=(pipe, log, address, ready), daemon=True
        )
        output.start()
        try:
            require_listener(ready, server, path)
            yield server
        finally:
            if server.poll() is None:
                server.terminate()
                try:
                    server.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    server.kill()
                    server.wait(timeout=10)
            output.join(timeout=10)


def require_listener(
    ready: Queue[bool], server: subprocess.Popen[bytes], log: Path
) -> None:
    try:
        if ready.get(timeout=30) and server.poll() is None:
            return
        reason = "exited before its TCP listener was ready"
    except Empty:
        reason = "timed out waiting for its TCP listener"
    details = log.read_text(errors="replace")[-4096:]
    raise RuntimeError(f"Local dyappd {reason}: {details}")
