@testable import DYApp
import XCTest

final class NetworkResumeTests: XCTestCase {
    func testOnlyActivePhaseRequestsSelectionResume() {
        XCTAssertTrue(networkResumePhase(.active))
        XCTAssertFalse(networkResumePhase(.inactive))
        XCTAssertFalse(networkResumePhase(.background))
        XCTAssertNoThrow(try resumeNetworkSelection())
        resumeNetworkSelectionOnActive()
    }
}
