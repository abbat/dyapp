"""Control one synthetic mailbox on a disposable native test daemon."""

import json
import os
import re
import signal
import subprocess
import sys
import threading
import time
from collections.abc import Callable, Iterator, Mapping
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
from typing import TextIO

ADDRESS = "127.0.0.1:33445"
PORT = 33450
MAILBOX = re.compile(r"[0-9a-f]{64}")


class MailboxRefusal:
    def __init__(
        self,
        node: str,
        env: Mapping[str, str],
        reload_node: Callable[[], None],
        node_log: Path,
        receipt: TextIO,
    ) -> None:
        self.node = node
        self.env = env
        self.reload_node = reload_node
        self.node_log = node_log
        self.receipt = receipt
        self.mailbox: str | None = None

    def command(self, *args: str) -> str:
        result = subprocess.run(
            [self.node, *args],
            env=self.env,
            capture_output=True,
            text=True,
            timeout=10,
            check=False,
        )
        if result.returncode:
            raise RuntimeError(f"Fixture dyappd {args[0]} failed")
        return result.stdout

    def expect_info(self) -> None:
        reply = json.loads(self.command("info", ADDRESS))
        if reply.get("status") != "STATUS_OK":
            raise RuntimeError("The fixture node did not answer Info")

    def change(self, mailbox: str, *, refuse: bool) -> None:
        self.expect_info()
        verb = "add" if refuse else "remove"
        expected = (
            b"entries=1 added=1 removed=0"
            if refuse
            else b"entries=0 added=0 removed=1"
        )
        with self.node_log.open("rb") as running:
            running.seek(0, os.SEEK_END)
            self.command("deny", verb, mailbox)
            self.reload_node()
            deadline = time.monotonic() + 20
            pending = b""
            while time.monotonic() < deadline:
                self.expect_info()
                pending += re.sub(rb"\x1b\[[0-9;]*m", b"", running.read())
                if b"deny list loaded " + expected in pending:
                    print(
                        f"info=ok deny={verb}", file=self.receipt, flush=True
                    )
                    return
                pending = pending.rsplit(b"\n", 1)[-1]
        raise RuntimeError(f"The fixture node did not apply deny {verb}")

    def hold(self, mailbox: str) -> None:
        if self.mailbox is not None:
            raise ValueError("A synthetic mailbox is already held")
        self.mailbox = mailbox
        self.change(mailbox, refuse=True)

    def release(self) -> None:
        if self.mailbox is not None:
            self.change(self.mailbox, refuse=False)
            self.mailbox = None

    def cleanup(self) -> None:
        if self.mailbox is not None:
            self.command("deny", "remove", self.mailbox)
            self.reload_node()


@contextmanager
def mailbox_refusal_endpoint(
    node: str,
    env: Mapping[str, str],
    reload_node: Callable[[], None],
    node_log: Path,
    report: Path,
) -> Iterator[None]:
    with report.open("w") as receipt:
        refusal = MailboxRefusal(node, env, reload_node, node_log, receipt)

        class MailboxControl(BaseHTTPRequestHandler):
            def log_message(self, _format: str, *args: object) -> None:
                # The request path contains the synthetic mailbox address.
                pass

            def do_POST(self) -> None:
                action, _, mailbox = self.path.removeprefix("/").partition("/")
                if not MAILBOX.fullmatch(mailbox):
                    self.send_error(400)
                    return
                try:
                    if action == "hold":
                        refusal.hold(mailbox)
                    elif action == "release" and mailbox == refusal.mailbox:
                        refusal.release()
                    else:
                        raise ValueError(
                            "Unexpected mailbox fixture operation"
                        )
                except ValueError:
                    self.send_error(409)
                except (
                    OSError,
                    RuntimeError,
                    subprocess.SubprocessError,
                ) as error:
                    print(
                        f"fixture failure: {error}", file=receipt, flush=True
                    )
                    self.send_error(503)
                else:
                    self.send_response(204)
                    self.end_headers()

        with HTTPServer(("127.0.0.1", PORT), MailboxControl) as server:
            worker = threading.Thread(target=server.serve_forever, daemon=True)
            worker.start()
            try:
                yield
            finally:
                server.shutdown()
                worker.join()
                refusal.cleanup()


def android_endpoint(node: str, control: Path, log: Path) -> None:
    def reload_node() -> None:
        result = subprocess.run(
            ["bash", control, "command", log.parent, "reload"],
            check=True,
            text=True,
            capture_output=True,
            timeout=10,
        )
        if result.stdout.strip() != "reload signalled":
            raise RuntimeError(
                "The Android fixture daemon did not receive SIGHUP"
            )

    ending = threading.Event()

    def stop(_signal: int, _frame: object) -> None:
        ending.set()

    signal.signal(signal.SIGTERM, stop)
    with mailbox_refusal_endpoint(
        node, os.environ, reload_node, log.with_name("node.log"), log
    ):
        ending.wait()


if __name__ == "__main__":
    android_endpoint(sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3]))
