"""Practice C3: report the OpenSSF Scorecard score against its baseline.

Reads the JSON result of scorecard-action and lists weak checks below the
baseline or the practice's target of 7.0.
"""

import argparse
import json
from pathlib import Path
import tomllib
from typing import NotRequired, TypedDict


class ScoreCheck(TypedDict):
    name: str
    score: float
    reason: str
    details: NotRequired[list[str] | None]


class Scorecard(TypedDict):
    score: float
    checks: list[ScoreCheck]


BASELINES = Path(__file__).with_name("baselines.toml")
TARGET = 7.0


def check(
    result: Scorecard, baseline: float, *, advisory: bool = False
) -> str:
    """Report the aggregate and explain low scores."""
    score = result["score"]
    weak = sorted(
        (c for c in result["checks"] if 0 <= c["score"] < 10),
        key=lambda c: c["score"],
    )
    details = []
    for item in weak:
        details.append(f"  {item['name']}: {item['score']} - {item['reason']}")
        if item["name"] == "Vulnerabilities":
            details.extend(
                f"    {line}"
                for line in item.get("details") or []
                if line.startswith("Warn: Project is vulnerable to:")
            )
    lines = [f"Scorecard {score} (baseline {baseline}, target {TARGET})"]
    if score < baseline:
        if not advisory:
            raise ValueError(
                f"Scorecard {score} < baseline {baseline} "
                "(tests/scripts/baselines.toml)\n" + "\n".join(details)
            )
        lines.append(f"Advisory: score is below the baseline of {baseline}")
    if score >= baseline + 0.5:
        lines.append(
            "Raise [scorecard] score in "
            "tests/scripts/baselines.toml to "
            f"{score}"
        )
    if score < max(baseline, TARGET):
        lines += details
    return "\n".join(lines)


if __name__ == "__main__":
    from check_wrapper import wrap

    wrap("scorecard")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--advisory", action="store_true")
    parser.add_argument("--summary", type=Path)
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    result = json.loads(args.report.read_text())
    baseline = tomllib.loads(BASELINES.read_text())["scorecard"]["score"]
    report = check(result, baseline, advisory=args.advisory)
    if args.summary is not None:
        with args.summary.open("a", encoding="utf-8") as summary:
            summary.write(report + "\n")
    print(report)
