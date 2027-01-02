@testable import DYApp
import XCTest

final class OSBaselineTests: XCTestCase {
    func testIOS15AndNewerAreSupported() {
        XCTAssertTrue(
            supportedIOSVersion(
                OperatingSystemVersion(majorVersion: 15, minorVersion: 0, patchVersion: 0)
            )
        )
        XCTAssertTrue(
            supportedIOSVersion(
                OperatingSystemVersion(majorVersion: 18, minorVersion: 2, patchVersion: 1)
            )
        )
    }

    func testOlderIOSIsRefused() {
        XCTAssertFalse(
            supportedIOSVersion(
                OperatingSystemVersion(majorVersion: 14, minorVersion: 8, patchVersion: 1)
            )
        )
    }

    func testUnknownIOSVersionIsRefused() {
        XCTAssertFalse(supportedIOSVersion(nil))
    }
}
