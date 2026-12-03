@testable import DYApp
import UIKit
import XCTest

final class SafetyQRTests: XCTestCase {
    func testScanRequiresTheCurrentContactInTheCorrectOrder() throws {
        guard #available(iOS 17.0, *) else {
            throw XCTSkip("Vision binary QR payloads unavailable")
        }
        let mine = String(repeating: "00", count: 32)
        let contact = String(repeating: "11", count: 32)
        let expected = try XCTUnwrap(safetyQrPayload(mine: contact, theirs: mine))
        let reversed = try XCTUnwrap(safetyQrPayload(mine: mine, theirs: contact))
        XCTAssertTrue(safetyQRMatches(try photo(expected), expected: expected))
        XCTAssertFalse(safetyQRMatches(try photo(reversed), expected: expected))
        XCTAssertFalse(safetyQRMatches(Data("invalid image".utf8), expected: expected))
    }

    private func photo(_ payload: Data) throws -> Data {
        let image = try XCTUnwrap(safetyQRImage(payload))
        let size = CGSize(width: image.width + 48, height: image.height + 48)
        let renderer = UIGraphicsImageRenderer(size: size)
        return try XCTUnwrap(
            renderer.image { context in
                UIColor.white.setFill()
                context.fill(CGRect(origin: .zero, size: size))
                UIImage(cgImage: image).draw(at: CGPoint(x: 24, y: 24))
            }.pngData())
    }
}
