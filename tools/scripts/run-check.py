"""Run a mapped check with concise diagnostics and a retained raw log."""

import argparse
from collections.abc import Sequence
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time
import uuid

from check_dispatch import CheckPolicy, DiagnosticPolicy

from capture import Capture

ROOT = Path(__file__).resolve().parents[2]
FIX = "docs/development/code-quality.md#check-output"
ANSI = re.compile(r"\x1b\[[0-?]*[ -/]*[@-~]")


def gradle_errors(lines: Sequence[str]) -> list[str]:
    start = next(
        (i for i, line in enumerate(lines) if line.startswith("FAILURE:")),
        None,
    )
    if start is None:
        return []
    selected = [
        line
        for line in lines[:start]
        if re.search(r"^(?:e:|.+: error:)", line)
    ]
    for line in lines[start + 1 :]:
        if line.startswith("* Try:"):
            break
        if line and not line.startswith(("* ", "> Task ", "BUILD ")):
            selected.append(line)
    return selected


def json_diagnostics(text: str, policy: DiagnosticPolicy) -> list[str]:
    try:
        errors = json.loads(text)["errors"]
        if not isinstance(errors, list):
            return []
        selected: list[str] = []
        for error in errors:
            if not isinstance(error, str) or not error.strip():
                continue
            error = ANSI.sub("", error)
            parts = error.splitlines()
            if "pattern" in policy and len(parts) > 1:
                selected.extend(
                    line
                    for line in parts
                    if re.search(policy["pattern"], line)
                )
            else:
                selected.append(error)
        return selected
    except (ValueError, KeyError, TypeError):
        return []


def rust_diagnostics(text: str, lines: Sequence[str]) -> list[str]:
    start = next(
        (i for i, line in enumerate(lines) if line == "failures:"), None
    )
    if start is None:
        # cargo-nextest reports each failure as `FAIL [ time] test`.
        start = next(
            (
                i
                for i, line in enumerate(lines)
                if re.match(r"^\s+(?:FAIL|TIMEOUT|SIG\w+) \[", line)
            ),
            None,
        )
    if start is not None:
        return [line for line in lines[start:] if line]
    pattern = r"^(?:error(?:\[[^]]+\])?:|\s*-->\s)"
    return diagnostics(text, {"format": "lines", "pattern": pattern})


def unittest_diagnostics(lines: Sequence[str]) -> list[str]:
    starts = [
        i
        for i, line in enumerate(lines)
        if line.startswith(("FAIL:", "ERROR:"))
    ]
    if not starts:
        return []
    selected = []
    for line in lines[starts[0] :]:
        if line.startswith("Ran "):
            break
        if line and set(line) not in ({"="}, {"-"}):
            selected.append(line)
    return selected


def line_diagnostics(
    lines: list[str],
    policy: DiagnosticPolicy,
) -> list[str]:
    if policy.get("details") and "DETAILS:" in lines:
        return [line for line in lines[lines.index("DETAILS:") + 1 :] if line]
    if policy.get("nested"):
        # First frame to last log line: an inner wrapper drops the FAIL
        # headers of later frames, so all frames before it are kept.
        starts = [
            i for i, line in enumerate(lines) if line.startswith("FAIL ")
        ]
        ends = [
            i
            for i, line in enumerate(lines)
            if line.endswith(": raw captured output")
        ]
        if starts:
            end = ends[-1] + 1 if ends and ends[-1] > starts[0] else len(lines)
            return lines[starts[0] : end]
    if policy.get("gradle"):
        selected = gradle_errors(lines)
        if selected:
            return selected
    pattern = re.compile(policy["pattern"])
    return [line for line in lines if pattern.search(line)]


def diagnostics(text: str, policy: DiagnosticPolicy) -> list[str]:
    lines = ANSI.sub("", text).splitlines()
    kind = policy["format"]
    if kind == "json":
        return json_diagnostics(text, policy)
    if kind == "python":
        starts = [
            i
            for i, line in enumerate(lines)
            if re.match(r"^[\w.]*(?:Error|Exception):", line)
        ]
        return [line for line in lines[starts[-1] :] if line] if starts else []
    if kind == "rust-test":
        return rust_diagnostics(text, lines)
    if kind == "unittest":
        return unittest_diagnostics(lines)
    if kind == "lines":
        return line_diagnostics(lines, policy)
    raise ValueError(f"Unknown diagnostic format: {kind!r}")


def mapped_frame(selected: Sequence[str]) -> bool:
    if len(selected) < 3:
        return False
    shape = (
        re.match(r"^FAIL .+: .+$", selected[0]),
        selected[1].startswith("FIX: docs/"),
        selected[2] == "DETAILS:",
        sum(line.startswith("FAIL ") for line in selected) == 1,
    )
    if not all(shape):
        return False
    try:
        policies: dict[str, CheckPolicy] = json.loads(
            (ROOT / "tools/scripts/check-output.json").read_text()
        )
        return any(
            policy.get("fix") == selected[1][5:]
            for policy in policies.values()
            if isinstance(policy, dict)
        )
    except (OSError, ValueError, AttributeError):
        return False


def failure(
    name: str,
    fix: str,
    status: int,
    selected: Sequence[str],
    log: str | os.PathLike[str] | None = None,
) -> int:
    if status > 0 and mapped_frame(selected):
        print("\n".join(selected))
    else:
        if selected and selected[0].startswith("FAIL "):
            selected = [
                line
                for line in selected
                if not line.startswith(("FAIL ", "FIX:", "DETAILS:"))
            ]
        cause = (
            selected[0]
            if selected
            else f"exit {status}; no recognized diagnostic"
        )
        if status < 0:
            cause = f"terminated by signal {-status}"
        cause = " ".join(cause.splitlines())[:200]
        print(f"FAIL {name}: {cause}")
        print(f"FIX: {fix}")
        print("DETAILS:")
        for line in selected:
            print(line)
    if log is not None:
        print(f"{log}: raw captured output")
    return 128 - status if status < 0 else status


def write_run_report(
    log: Path, name: str, status: int, started: float
) -> None:
    report = {
        "schema_version": 1,
        "check": name,
        "exit_code": status,
        "duration_ms": max(0, round((time.monotonic() - started) * 1000)),
    }
    log.with_suffix(".json").write_text(
        json.dumps(report, sort_keys=True) + "\n", encoding="utf-8"
    )


def run(
    name: str,
    command: Sequence[str],
    policy: CheckPolicy,
    directory: Path,
) -> int:
    directory.mkdir(parents=True, exist_ok=True)
    log = directory / f"{name}-{uuid.uuid4().hex}.log"
    started = time.monotonic()
    captured = Capture(log_file=log)
    descriptor, drain = captured.pipe()
    status = 0
    try:
        try:
            status = subprocess.run(
                command,
                stdout=descriptor,
                stderr=subprocess.STDOUT,
                check=False,
            ).returncode
        except OSError as error:
            captured.write(f"{type(error).__name__}: {error}\n".encode())
            status = 127
        except KeyboardInterrupt:
            status = 130
    finally:
        os.close(descriptor)
        drain.join(timeout=10)
        captured.close()
        write_run_report(log, name, status, started)
    if status == 0:
        print(f"OK {name}")
        return 0
    text = captured.getvalue().decode(errors="replace")
    selected = diagnostics(text, policy)
    if not selected:
        selected = diagnostics(text, {"format": "python"})
    return failure(name, policy["fix"], status, selected, log)


def main() -> int:
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="backslashreplace")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--log-dir", type=Path, default=ROOT / "build" / "check-output"
    )
    parser.add_argument("check")
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    try:
        policies: dict[str, CheckPolicy] = json.loads(
            (ROOT / "tools/scripts/check-output.json").read_text()
        )
        if not re.fullmatch(r"[a-z][a-z0-9-]*", args.check):
            raise ValueError(f"Invalid check name: {args.check!r}")
        if args.check not in policies:
            raise ValueError(f"Unmapped check: {args.check!r}")
        command = args.command
        if command[:1] == ["--"]:
            command = command[1:]
        if not command:
            raise ValueError("A check command is required after --")
        policy = policies[args.check]
        if not policy["fix"].startswith("docs/") or "#" not in policy["fix"]:
            raise ValueError("FIX needs a repository documentation anchor")
        if "pattern" in policy:
            re.compile(policy["pattern"])
        diagnostics("", policy)
        return run(args.check, command, policy, args.log_dir)
    except (OSError, ValueError, KeyError, TypeError, re.error) as error:
        return failure("check-output", FIX, 1, [str(error)])


if __name__ == "__main__":
    raise SystemExit(main())
