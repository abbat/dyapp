"""Require every expected platform CI job to complete successfully."""

import argparse
import json
import os

REQUIRED = {
    "core",
    "docker",
    "docker-emulators",
    "linux",
    "ios-build",
    "apple",
    "apple-macos",
    "windows",
}


SCOPES = {
    "full": REQUIRED,
    "docs": set(),
    "guard": set(),
    "readme-capture": {"docker", "linux"},
    "core": {"core"},
    "mobile": {"core", "ios-build", "apple", "docker", "docker-emulators"},
}

PLATFORMS = {
    "ios": {"ios-build", "apple"},
    "android": {"docker", "docker-emulators"},
    "linux": {"linux"},
    "macos": {"apple-macos"},
    "windows": {"windows"},
}


def selected_jobs(scope: str) -> set[str]:
    if scope in SCOPES:
        return SCOPES[scope]
    parts = scope.split("+")
    if parts != sorted(set(parts)) or not PLATFORMS.keys() >= set(parts):
        raise ValueError("Missing or invalid CI selection")
    return {"core"}.union(*(PLATFORMS[part] for part in parts))


def validate(results: object, scope: str | None = None) -> None:
    if not isinstance(results, dict) or not results:
        raise ValueError("Missing or invalid CI job inventory")
    states = {
        name: value.get("result") if isinstance(value, dict) else value
        for name, value in results.items()
    }
    if scope is not None and states.get("plan") != "success":
        plan = states.get("plan", "missing")
        raise ValueError(f"CI planner did not succeed: {plan}")
    selected = selected_jobs("full" if scope is None else scope)
    expected = REQUIRED | {"plan"} if scope is not None else REQUIRED
    errors = [f"{name}: missing" for name in sorted(expected - states.keys())]
    for name, state in sorted(states.items()):
        wanted = "success" if name in selected or name == "plan" else "skipped"
        if name not in expected or state != wanted:
            errors.append(f"{name}: {state!r}, expected {wanted}")
    if errors:
        raise ValueError("CI jobs not successful: " + "; ".join(errors))


if __name__ == "__main__":
    from check_wrapper import wrap

    wrap("ci-results")
    argparse.ArgumentParser(description=__doc__).parse_args()
    validate(json.loads(os.environ["RESULTS"]), os.environ.get("CI_SCOPE"))
    print("All selected CI jobs passed")
