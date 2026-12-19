"""Require the selected reusable Core jobs to succeed."""

import json
import os

from check_wrapper import wrap


JOBS = {
    "quality": "quality",
    "build": "core",
    "mutants": "mutants",
    "fuzz": "fuzz",
}


def validate(selection: object, results: object) -> None:
    if (
        not isinstance(selection, dict)
        or selection.keys() != JOBS.keys()
        or not all(isinstance(value, bool) for value in selection.values())
        or not any(selection.values())
    ):
        raise ValueError("Missing or invalid Core selection")
    if not isinstance(results, dict) or results.keys() != set(JOBS.values()):
        raise ValueError("Missing or invalid Core job inventory")
    for capability, job in JOBS.items():
        required = "success" if selection[capability] else "skipped"
        result = results[job]
        status = result.get("result") if isinstance(result, dict) else None
        if status != required:
            raise ValueError(f"{job}: {status!r}, expected {required}")


def main() -> None:
    wrap("ci-results")
    try:
        validate(
            json.loads(os.environ["CORE_SELECTION"]),
            json.loads(os.environ["CORE_RESULTS"]),
        )
    except (KeyError, ValueError) as error:
        raise SystemExit(f"Core jobs: error: {error}") from None
    print("All selected Core jobs passed")


if __name__ == "__main__":
    main()
