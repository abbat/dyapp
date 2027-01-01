"""Require completed instrumentation and every expected test identity."""

import argparse
import json
from pathlib import Path
import re

PACKAGE = re.compile(r"^package\s+([A-Za-z_][\w.]*)", re.MULTILINE)
CLASS = re.compile(r"^class\s+([A-Za-z_]\w*)", re.MULTILINE)
TEST = re.compile(r"@Test\s*(?:\n\s*)?fun\s+(?:`([^`]+)`|([A-Za-z_]\w*))\s*\(")
REPORTED = re.compile(r"^\d+\) (.+)\(([A-Za-z_][\w.$]*)\)$")
BLOCK_COMMENT = re.compile(r"/\*.*?\*/", re.DOTALL)
IGNORE = re.compile(r"@Ignore\s*$")


def file_tests(path: Path) -> set[str]:
    """Read one Kotlin file without treating excluded declarations as tests."""
    text = BLOCK_COMMENT.sub("", path.read_text())
    package_match = PACKAGE.search(text)
    package = package_match.group(1) if package_match else ""
    classes = [
        (
            match.start(),
            match.group(1),
            IGNORE.search(text[: match.start()].rstrip()),
        )
        for match in CLASS.finditer(text)
    ]
    expected = set()
    for match in TEST.finditer(text):
        if IGNORE.search(text[: match.start()].rstrip()):
            continue
        current = next(
            (item for item in reversed(classes) if item[0] < match.start()),
            None,
        )
        if current is None or current[2]:
            continue
        method = match.group(1) or match.group(2)
        expected.add(f"{package}.{current[1]}#{method}")
    return expected


def declared_tests(root: Path, not_class: str) -> set[str]:
    """Read source identities minus runner and Ignore exclusions."""
    expected = set()
    for path in root.rglob("*.kt"):
        expected.update(file_tests(path))
    excluded = {item for item in not_class.split(",") if item}
    excluded_classes = {item for item in excluded if "#" not in item}
    return {
        test
        for test in expected
        if (
            test not in excluded
            and test.split("#", 1)[0] not in excluded_classes
        )
    }


def reported_tests(output: str) -> set[str]:
    """Read class#method identities from every completed or failed test row."""
    return {
        f"{match.group(2)}#{match.group(1)}"
        for line in output.splitlines()
        if (match := REPORTED.match(line))
    }


def main() -> None:
    if __name__ == "__main__":
        from check_wrapper import wrap

        wrap("instrumentation")

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    parser.add_argument("minimum", type=int, nargs="?", default=3)
    parser.add_argument("--expected-from-source", type=Path)
    parser.add_argument("--not-class", default="")
    args = parser.parse_args()
    output = args.report.read_text()
    print(output)
    if re.search(
        r"^INSTRUMENTATION_STATUS_CODE: -(?:3|4)$", output, re.MULTILINE
    ):
        raise RuntimeError(
            "Skipped Android instrumentation: ignored or assumed test"
        )
    match = re.search(r"^OK \((\d+) tests?\)$", output, re.MULTILINE)
    if (
        not match
        or int(match.group(1)) < args.minimum
        or "FAILURES!!!" in output
    ):
        raise RuntimeError("Missing, incomplete, or failed Android UI suite")
    last_line = output.strip().splitlines()[-1]
    if "INSTRUMENTATION_" in output:
        if last_line != "INSTRUMENTATION_CODE: -1":
            raise RuntimeError("Instrumentation did not finish successfully")
    elif last_line != match.group(0):
        raise RuntimeError(
            "Incomplete or failed human-readable instrumentation"
        )
    if args.expected_from_source:
        expected = declared_tests(args.expected_from_source, args.not_class)
        missing = sorted(expected - reported_tests(output))
        if missing:
            raise RuntimeError(
                "Declared tests missing from report: " + ", ".join(missing)
            )
    args.report.with_suffix(".json").write_text(
        json.dumps(
            {
                "platform": "android",
                "tests": int(match.group(1)),
                "passed": True,
            },
            indent=2,
        )
        + "\n"
    )


if __name__ == "__main__":
    main()
