import XCTest

extension ChatsUITests {
    func testGroupHistoryInEnglishAtAccessibilityTextSize() {
        assertGroupHistory(language: "en", locale: "en_US", created: "created the group")
    }

    func testGroupHistoryInRussianAtAccessibilityTextSize() {
        assertGroupHistory(
            language: "ru",
            locale: "ru_RU",
            created: "\u{441}\u{43e}\u{437}\u{434}\u{430}\u{43b}(\u{430})"
                + " \u{433}\u{440}\u{443}\u{43f}\u{43f}\u{443}"
        )
    }

    @MainActor
    private func assertGroupHistory(language: String, locale: String, created: String) {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off",
            "--ui-test-slot-root=\(UUID().uuidString)",
            "--ui-test-group-peer",
            "-AppleLanguages",
            "(\(language))",
            "-AppleLocale",
            locale,
            "-UIPreferredContentSizeCategoryName",
            "UICTContentSizeCategoryAccessibilityM",
        ]
        launchPublishedOwner(app)
        reveal(app.buttons["chats-open"], in: app, timeout: 30).tap()
        let row = app.buttons["group-1"]
        XCTAssertTrue(row.waitForExistence(timeout: 150), app.debugDescription)
        row.tap()
        XCTAssertTrue(
            app.descendants(matching: .any)["group-history"].waitForExistence(timeout: 30),
            app.debugDescription
        )
        XCTAssertTrue(
            app.descendants(matching: .any)["group-event"].waitForExistence(timeout: 30),
            app.debugDescription
        )
        XCTAssertTrue(
            shownText(created, in: app).waitForExistence(timeout: 30), app.debugDescription)
        XCTAssertFalse(app.staticTexts["groups-load-failed"].exists)
        reveal(app.buttons["group-back"], in: app).tap()
        XCTAssertTrue(row.waitForExistence(timeout: 30), app.debugDescription)
        app.terminate()
    }
}
