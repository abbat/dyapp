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

    func testCreateGroupAndInviteInEnglish() {
        assertCreateGroupAndInvite(language: "en", locale: "en_US", created: "Invite created")
    }

    func testCreateGroupAndInviteInRussian() {
        assertCreateGroupAndInvite(
            language: "ru",
            locale: "ru_RU",
            created: "\u{41f}\u{440}\u{438}\u{433}\u{43b}\u{430}\u{448}\u{435}\u{43d}\u{438}\u{435}"
                + " \u{441}\u{43e}\u{437}\u{434}\u{430}\u{43d}\u{43e}"
        )
    }

    func testMemberRemovalShowsFullTargetAndUpdatesActions() {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off",
            "--ui-test-slot-root=\(UUID().uuidString)",
            "--ui-test-group-peer",
            "-UIPreferredContentSizeCategoryName",
            "UICTContentSizeCategoryAccessibilityM",
        ]
        launchPublishedOwner(app)
        reveal(app.buttons["chats-open"], in: app, timeout: 30).tap()
        let row = app.buttons["group-1"]
        XCTAssertTrue(row.waitForExistence(timeout: 150), app.debugDescription)
        row.tap()
        let remove = app.buttons.matching(
            NSPredicate(format: "identifier BEGINSWITH %@", "group-remove-")
        ).firstMatch
        XCTAssertTrue(remove.waitForExistence(timeout: 60), app.debugDescription)
        remove.tap()
        XCTAssertTrue(
            app.staticTexts["group-member-target"].waitForExistence(timeout: 30),
            app.debugDescription
        )
        reveal(app.buttons["group-member-confirm"], in: app).tap()
        waitGone(remove, in: app)
        XCTAssertFalse(app.staticTexts["group-member-failed"].exists)
        app.terminate()
    }

    @MainActor
    private func assertCreateGroupAndInvite(language: String, locale: String, created: String) {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off",
            "--ui-test-slot-root=\(UUID().uuidString)",
            "-AppleLanguages",
            "(\(language))",
            "-AppleLocale",
            locale,
            "-UIPreferredContentSizeCategoryName",
            "UICTContentSizeCategoryAccessibilityM",
        ]
        launchPublishedOwner(app)
        reveal(app.buttons["chats-open"], in: app, timeout: 30).tap()
        reveal(app.buttons["group-create"], in: app).tap()
        reveal(app.textFields["group-name"], in: app).typeText("Native team")
        reveal(app.buttons["group-action-confirm"], in: app).tap()
        let row = app.buttons["group-1"]
        XCTAssertTrue(row.waitForExistence(timeout: 60), app.debugDescription)
        row.tap()
        reveal(app.buttons["group-invite"], in: app, timeout: 60).tap()
        reveal(app.textFields["group-max-uses"], in: app).typeText("2")
        reveal(app.buttons["group-action-confirm"], in: app).tap()
        XCTAssertTrue(
            shownText(created, in: app).waitForExistence(timeout: 30), app.debugDescription)
        XCTAssertTrue(app.staticTexts["group-invite-link"].waitForExistence(timeout: 30))
        reveal(app.buttons["group-invite-copy"], in: app).tap()
        reveal(app.buttons["group-action-confirm"], in: app).tap()
        reveal(app.buttons["group-back"], in: app).tap()
        reveal(app.buttons["group-join"], in: app).tap()
        reveal(app.buttons["group-action-confirm"], in: app).tap()
        XCTAssertTrue(app.staticTexts["group-action-validation"].waitForExistence(timeout: 10))
        app.terminate()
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
