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
    "ios": {"core", "ios-build", "apple"},
    "android": {"core", "docker", "docker-emulators"},
    "mobile": {"core", "ios-build", "apple", "docker", "docker-emulators"},
}


def validate(results: object, scope: str | None = None) -> None:
    if not isinstance(results, dict) or not results:
        raise ValueError("Missing or invalid CI job inventory")
    selected = SCOPES.get("full" if scope is None else scope)
    if selected is None:
        raise ValueError("Missing or invalid CI selection")
    expected = REQUIRED | {"plan"} if scope is not None else REQUIRED
    errors = [f"{name}: missing" for name in sorted(expected - results.keys())]
    for name, value in sorted(results.items()):
        state = value.get("result") if isinstance(value, dict) else value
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
