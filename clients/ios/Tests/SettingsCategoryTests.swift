@testable import DYApp
import XCTest

final class SettingsCategoryTests: XCTestCase {
    func testEveryTopLevelCategoryHasItsEstablishedIcon() {
        let expected: [(SettingsCategory, String)] = [
            (.account, "person"),
            (.appearance, "paintpalette"),
            (.privacy, "shield"),
            (.notifications, "bell"),
            (.photos, "photo"),
            (.about, "info.circle"),
        ]
        for (category, icon) in expected {
            XCTAssertEqual(category.icon, icon)
        }
        XCTAssertEqual(SettingsCategory.allCases.count, expected.count)
    }
}
