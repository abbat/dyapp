"""Reject missing, empty, failed or skipped native XCTest inventories."""

import json
from pathlib import Path
import sys
from collections.abc import Mapping
from typing import TypedDict, cast

from apple_profile_inventory import XCTestNode, validate_profile_inventory


class XCTestCounts(TypedDict):
    totalTestCount: int
    passedTests: int
    failedTests: int
    skippedTests: int


def validate(summary: Mapping[str, object], *, single: bool = False) -> int:
    keys = ("totalTestCount", "passedTests", "failedTests", "skippedTests")
    if any(type(summary.get(key)) is not int for key in keys):
        raise ValueError("Missing or invalid xcresult summary counts")
    counts = cast(XCTestCounts, summary)
    total = counts["totalTestCount"]
    if (single and total != 1) or (not single and total < 3):
        raise ValueError("Incomplete native unit/UI inventory")
    if counts["failedTests"] or counts["skippedTests"]:
        raise ValueError("Failed or skipped native tests")
    if counts["passedTests"] != counts["totalTestCount"]:
        raise ValueError("Unfinished native tests")
    if summary.get("result") != "Passed":
        raise ValueError("Native test result is not Passed")
    return counts["passedTests"]


SEARCH_SCENARIOS = (
    "testCancelKeepsReplacementAfterLateCompletion",
    "testContinuationKeepsOriginalQueryAndOnlyAddsVerifiedRows",
    "testContinuationRejectsForgedRowsAndOffersRetryInRussian",
    "testEmployerModesFilterTheVerifiedSampleAndShowThePrivacyNotice",
    "testEmptySearchExplainsWhatToChangeInEnglishAndRussian",
    "testFoundRowOpensItsProfileAndBackKeepsTheSample",
    "testInterestFromPublicationMatchesCanonicalSearch",
    "testMalformedSearchOffersRetryInEnglishAndRussian",
    "testPassedProfileCanBeRestoredFromSettings",
    "testPlaceNarrowsTheNodeSampleAndResolvesTheFoundProfileName",
    "testSampleOffersFiltersThatRefuseBadRanges",
    "testSearchScreensInEnglish",
    "testSearchScreensInRussian",
    "testTimedOutSearchOffersRetryInEnglishAndRussian",
)


def passed_cases(node: XCTestNode) -> set[str]:
    if node.get("nodeType") == "Test Case":
        if node.get("result") == "Passed":
            return {node.get("nodeIdentifier", "")}
        return set()
    children = node.get("testNodes", node.get("children", []))
    return set().union(*(passed_cases(child) for child in children))


def validate_search_inventory(report: XCTestNode) -> None:
    expected = {f"SearchUITests/{name}()" for name in SEARCH_SCENARIOS}
    missing = expected - passed_cases(report)
    if missing:
        names = ", ".join(sorted(missing))
        raise ValueError(f"Missing passing iOS search scenarios: {names}")


if __name__ == "__main__":
    from check_wrapper import wrap

    wrap("apple-results")
    count = validate(
        json.loads(Path(sys.argv[1]).read_text()),
        single="--single" in sys.argv[2:],
    )
    if "--search" in sys.argv[2:]:
        report = Path(sys.argv[1]).with_name("tests.json")
        validate_search_inventory(json.loads(report.read_text()))
    if "--profile" in sys.argv[2:]:
        report = Path(sys.argv[1]).with_name("tests.json")
        validate_profile_inventory(json.loads(report.read_text()))
    print(f"{count} native tests passed")
