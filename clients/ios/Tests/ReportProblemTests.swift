@testable import DYApp
import XCTest

final class ReportProblemTests: XCTestCase {
    @MainActor
    func testAboutUsesTheProjectIssueForm() {
        XCTAssertEqual(
            ReportProblemLink.issueForm?.absoluteString,
            "https://github.com/abbat/dyapp/issues/new/choose")
    }
}
