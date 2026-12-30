@testable import DYApp
import SwiftUI
import XCTest

final class CountBadgeTests: XCTestCase {
    @MainActor
    func testCirclesAndCapsulesKeepTheirGeometryAtAccessibilitySizes() {
        for size in [DynamicTypeSize.large, .accessibility3] {
            let one = badgeSize(1, typeSize: size)
            let nine = badgeSize(9, typeSize: size)
            let ten = badgeSize(10, typeSize: size)
            let hundred = badgeSize(100, typeSize: size)
            XCTAssertEqual(one.width, one.height, accuracy: 0.5)
            XCTAssertEqual(nine.width, nine.height, accuracy: 0.5)
            XCTAssertEqual(one.height, nine.height, accuracy: 0.5)
            XCTAssertGreaterThan(ten.width, ten.height)
            XCTAssertGreaterThan(hundred.width, ten.width)
            XCTAssertEqual(ten.height, one.height, accuracy: 0.5)
            XCTAssertEqual(hundred.height, one.height, accuracy: 0.5)
        }
    }

    @MainActor
    private func badgeSize(_ count: Int, typeSize: DynamicTypeSize) -> CGSize {
        let host = UIHostingController(
            rootView: CountBadge(count: count, style: .accent).dynamicTypeSize(typeSize))
        return host.sizeThatFits(in: CGSize(width: 390, height: CGFloat.greatestFiniteMagnitude))
    }
}
