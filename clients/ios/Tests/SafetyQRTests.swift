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
        XCTAssertFalse(safetyQRMatches(try photo(expected, copies: 2), expected: expected))
        XCTAssertFalse(safetyQRMatches(Data("invalid image".utf8), expected: expected))
    }

    private func photo(_ payload: Data, copies: Int = 1) throws -> Data {
        let image = try XCTUnwrap(safetyQRImage(payload))
        let stride = image.width + 48
        let size = CGSize(width: stride * copies, height: image.height + 48)
        let renderer = UIGraphicsImageRenderer(size: size)
        return try XCTUnwrap(
            renderer.image { context in
                UIColor.white.setFill()
                context.fill(CGRect(origin: .zero, size: size))
                for index in 0..<copies {
                    UIImage(cgImage: image).draw(at: CGPoint(x: 24 + stride * index, y: 24))
                }
            }.pngData())
    }
}
