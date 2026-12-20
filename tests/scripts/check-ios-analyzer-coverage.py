"""Require native compiler arguments for every handwritten iOS app source."""

import argparse
from pathlib import Path
import shlex


def expand_responses(
    arguments: list[str], derived: Path, opened: set[Path]
) -> set[str]:
    """Collect arguments in the same response files read by SwiftLint."""
    pending = list(arguments)
    seen: set[str] = set()
    while pending:
        argument = pending.pop()
        if not argument.startswith("@"):
            seen.add(argument)
            continue
        response = Path(argument[1:]).resolve()
        if not response.is_relative_to(derived):
            raise ValueError(
                f"Compiler response is outside DerivedData: {response}"
            )
        if response not in opened:
            opened.add(response)
            pending.extend(response.read_text(encoding="utf-8").splitlines())
    return seen


def analyzed_sources(log: str, derived: Path) -> set[Path]:
    sources: set[Path] = set()
    opened: set[Path] = set()
    for line in log.splitlines():
        executable, separator, tail = line.partition("swiftc ")
        if not separator or not executable.strip().endswith("/"):
            continue
        args = shlex.split(tail)
        if "-module-name" not in args:
            continue
        module = args.index("-module-name") + 1
        if args[module : module + 1] != ["DYApp"]:
            continue
        sources.update(
            Path(argument).resolve()
            for argument in expand_responses(args, derived, opened)
            if argument.endswith(".swift")
        )
    return sources


def verify(log: Path, derived: Path, source: Path) -> int:
    expected = {path.resolve() for path in source.rglob("*.swift")}
    if not expected:
        raise ValueError("No handwritten iOS app sources found")
    actual = analyzed_sources(
        log.read_text(encoding="utf-8"), derived.resolve()
    )
    missing = expected - actual
    if missing:
        formatted = ", ".join(
            str(path.relative_to(source.resolve())) for path in sorted(missing)
        )
        raise ValueError(f"Missing iOS app compiler arguments: {formatted}")
    return len(expected)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("derived_data", type=Path)
    parser.add_argument("source", type=Path)
    args = parser.parse_args()
    try:
        count = verify(args.log, args.derived_data, args.source)
    except (OSError, ValueError) as error:
        parser.exit(1, f"FAIL iOS SwiftLint coverage: {error}\n")
    print(f"OK iOS SwiftLint compiler coverage ({count} source files)")


if __name__ == "__main__":
    main()
