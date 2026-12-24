"""Validate the native Android accessibility journey and negative receipt."""

import argparse
import json
from pathlib import Path


def validate(path: Path, kind: str) -> None:
    report = json.loads(path.read_text())
    if not isinstance(report, dict) or report.get("sdk") != 37:
        raise ValueError("The accessibility receipt is not from API 37")
    if kind == "journey":
        states = report.get("states")
        if (
            report.get("complete") is not True
            or not isinstance(states, list)
            or not states
            or not all(isinstance(state, str) and state for state in states)
            or len(set(states)) != len(states)
        ):
            raise ValueError("The native accessibility journey is incomplete")
    elif report.get("negative_observed") is not True:
        raise ValueError(
            "The native auditor did not reject the negative fixture"
        )
    print(f"Android accessibility receipt: {kind} verified")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kind", choices=("journey", "fixture"))
    parser.add_argument("path", type=Path)
    args = parser.parse_args()
    validate(args.path, args.kind)


if __name__ == "__main__":
    main()
