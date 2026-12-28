"""Source-bound iOS Profile XCTest inventory."""

from typing import TypedDict


PROFILE_SCENARIOS = (
    "testEmptySavedDraftPreviewPointsBackToTheEditor",
    "testFailedWithdrawalRetainsIdentityUntilExplicitRemoveAnyway",
    "testHideThenPublishShowsAgain",
    "testInterestEditingSurvivesUnrelatedSaveAndRestart",
    "testLegacySearchHideAtRussianAccessibilityTextSize",
    "testLegacySearchHideRequiresConfirmationAfterDismissal",
    "testPhotosAddMoveRemoveSurviveRestart",
    "testPlacePickerSavesOnlyASuggestedPlace",
    "testProfileDraftRestartFailedPublishAndSignedReadback",
    "testPublishedProfileEvidenceInEnglish",
    "testPublishedProfileEvidenceInRussian",
    "testTerminationDuringProofResumesTheConfirmedPublication",
    "testTypedFieldsRefuseBadHeightAndSurviveRestart",
)


class XCTestNode(TypedDict, total=False):
    nodeType: str
    nodeIdentifier: str
    result: str
    children: list["XCTestNode"]
    testNodes: list["XCTestNode"]


def test_cases(node: XCTestNode) -> list[XCTestNode]:
    if node.get("nodeType") == "Test Case":
        return [node]
    children = node.get("testNodes", node.get("children", []))
    return [case for child in children for case in test_cases(child)]


PROFILE_IDS = {f"ProfileUITests/{name}()" for name in PROFILE_SCENARIOS}


def profile_results(report: XCTestNode) -> dict[str, str]:
    cases = test_cases(report)
    results = {
        case.get("nodeIdentifier", ""): case.get("result", "")
        for case in cases
    }
    if len(cases) != len(results):
        raise ValueError("Duplicate iOS Profile test identifiers")
    return results


def validate_profile_inventory(
    report: XCTestNode, expected: set[str] = PROFILE_IDS
) -> None:
    results = profile_results(report)
    received = set(results)
    if received != expected:
        raise ValueError(
            "Wrong iOS Profile inventory: "
            f"missing={sorted(expected - received)}, "
            f"unexpected={sorted(received - expected)}"
        )
    if any(result != "Passed" for result in results.values()):
        raise ValueError("Expected passing results for all iOS Profile cases")
