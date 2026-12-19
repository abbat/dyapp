"""Observe WebKit child exits without consuming GLib's wait status."""

from __future__ import annotations

import json
import os
from pathlib import Path
import sys
import threading


class WebProcessExits:
    """Track direct WebKit children using stable Linux process descriptors."""

    def __init__(self) -> None:
        self.observers: dict[int, threading.Thread] = {}

    def discover(self) -> None:
        for task in Path("/proc/self/task").iterdir():
            try:
                children = (task / "children").read_text().split()
            except OSError:
                continue
            for child in children:
                self.attach(int(child))

    def collect(self) -> None:
        # A terminated process is already waitable or has been reaped. Bound
        # the handoff so another still-running child cannot stall shutdown.
        for observer in self.observers.values():
            observer.join(timeout=0.25)

    def attach(self, pid: int) -> None:
        previous = self.observers.get(pid)
        if previous is not None and previous.is_alive():
            return
        try:
            # Linux comm truncates executable names to 15 bytes.
            process_name = "WebKitWebProcess"[:15]
            if Path(f"/proc/{pid}/comm").read_text().strip() != process_name:
                return
            descriptor = os.pidfd_open(pid)
        except OSError:
            return

        observer = threading.Thread(
            target=self.observe, args=(pid, descriptor), daemon=True
        )
        self.observers[pid] = observer
        report(pid, event="observing")
        observer.start()

    @staticmethod
    def observe(pid: int, descriptor: int) -> None:
        try:
            status = os.waitid(os.P_PIDFD, descriptor, os.WEXITED | os.WNOWAIT)
            if status is not None:
                report(pid, code=status.si_code, status=status.si_status)
        except ChildProcessError:
            report(pid, missing="already reaped or not a direct child")
        except OSError as error:
            report(pid, missing=str(error))
        finally:
            os.close(descriptor)


def report(pid: int, **fields: int | str) -> None:
    print(
        f"prototype WebKit child exit: {json.dumps({'pid': pid, **fields})}",
        file=sys.stderr,
        flush=True,
    )
