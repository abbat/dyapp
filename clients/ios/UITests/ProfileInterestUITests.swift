import XCTest

extension ProfileUITests {
    func testInterestEditingSurvivesUnrelatedSaveAndRestart() {
        let app = unlockedApp()
        app.launchArguments += ["-AppleLanguages", "(en)", "-AppleLocale", "en_US"]
        app.launch()
        createIdentity(app)
        connectLocalNode(app)
        openProfile(app)
        let suffix = String(UUID().uuidString.prefix(6))
        replaceInterest("  E\u{301}COLE \(suffix)  ", in: app)
        XCTAssertTrue(saveDraftBeforePublication(app))

        app.terminate()
        app.launch()
        openProfile(app)
        XCTAssertEqual(interestValue(app), "\u{E9}cole \(suffix)")

        let name = revealEditable(app.textFields["profile-name"], in: app)
        name.tap()
        name.typeText("Unrelated edit\n")
        waitForProfileKeyboardDismissal(app)
        XCTAssertTrue(saveDraftBeforePublication(app))
        app.terminate()
        app.launch()
        openProfile(app)
        XCTAssertEqual(interestValue(app), "\u{E9}cole \(suffix)")

        replaceInterest("", in: app)
        XCTAssertTrue(saveDraftBeforePublication(app))
        app.terminate()
        app.launch()
        openProfile(app)
        XCTAssertEqual(interestValue(app), "")
        XCTAssertEqual(
            revealEditable(app.textFields["profile-name"], in: app).value as? String,
            "Unrelated edit")
        app.terminate()
    }

    private func replaceInterest(_ text: String, in app: XCUIApplication) {
        let field = revealEditable(app.textViews["profile-interests"], in: app)
        field.tap()
        let old = field.value as? String ?? ""
        field.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: old.count))
        typeSlowly(text, into: field)
        waitForProfileKeyboardDismissal(app)
    }

    private func interestValue(_ app: XCUIApplication) -> String {
        revealEditable(app.textViews["profile-interests"], in: app).value as? String ?? ""
    }
}
