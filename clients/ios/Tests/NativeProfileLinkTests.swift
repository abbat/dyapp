@testable import DYApp
import XCTest

final class NativeProfileLinkTests: XCTestCase {
    func testOnlyExactProfileLinksOpenThroughNativeBindings() throws {
        let peer = String(repeating: "a", count: 64)
        let link = try XCTUnwrap(profileLinkText(peerId: peer))
        XCTAssertEqual(profileLinkPeer(text: link), peer)

        for invalid in [
            link + String(repeating: "a", count: 4_096),
            String(link.dropLast(2)) + "\u{e9}",
            "https://example.invalid/\(peer)",
        ] {
            XCTAssertNil(profileLinkPeer(text: invalid))
        }
    }
}
