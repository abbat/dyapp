"""Run the signed search pagination fixture on the iOS simulator host."""

from collections.abc import Iterator
from contextlib import ExitStack, contextmanager
import json
import os
from pathlib import Path
import select
import subprocess
from typing import IO

from apple_test_logs import run

NAME = "android_search_pages"
BUILT_EXAMPLE = Path("build/debug/examples") / NAME
SCENARIOS = {
    "pages": 33449,
    "empty": 33450,
    "malformed": 33451,
    "timeout": 33452,
}


def build_search_fixture(reports: Path) -> None:
    run(
        [
            "cargo",
            "build",
            "--locked",
            "-p",
            "dyapp-client",
            "--example",
            NAME,
        ],
        reports / "search-fixture-build.log",
    )


def await_listener(output: IO[str] | None, report: Path, port: int) -> None:
    if output is None or not select.select([output], [], [], 30)[0]:
        raise RuntimeError("Search fixture did not report readiness")
    ready = output.readline()
    report.write_text(ready)
    if (
        not ready
        or json.loads(ready)["address"] != f"/ip4/127.0.0.1/tcp/{port}"
    ):
        raise RuntimeError(
            "Search fixture did not report its loopback listener"
        )


@contextmanager
def search_fixture(
    reports: Path, products: Path | None, platform: str, isolated: str | None
) -> Iterator[None]:
    if (
        platform != "ios"
        or isolated
        or os.environ.get("DYAPP_IOS_UI_FIXTURES") != "1"
        or os.environ.get("DYAPP_IOS_SHARD") not in {None, "search"}
    ):
        yield
        return
    if products is None:
        build_search_fixture(reports)
    binary = products / NAME if products else BUILT_EXAMPLE
    with ExitStack() as servers:
        for scenario, port in SCENARIOS.items():
            servers.enter_context(serve(binary, reports, scenario, port))
        yield


@contextmanager
def serve(
    binary: Path, reports: Path, scenario: str, port: int
) -> Iterator[None]:
    with (reports / f"search-fixture-{scenario}.log").open("w") as log:
        with subprocess.Popen(
            [str(binary), f"ios-{scenario}"],
            stdout=subprocess.PIPE,
            stderr=log,
            text=True,
        ) as server:
            try:
                report = reports / f"search-fixture-{scenario}.json"
                await_listener(server.stdout, report, port)
                yield
            finally:
                if server.poll() is None:
                    server.terminate()
                    try:
                        server.wait(timeout=10)
                    except subprocess.TimeoutExpired:
                        server.kill()
                        server.wait(timeout=10)
