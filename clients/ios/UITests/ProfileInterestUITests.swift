import XCTest

extension ProfileUITests {
    func testInterestEditingSurvivesUnrelatedSaveAndRestart() {
        let app = unlockedApp()
        app.launchArguments += ["-AppleLanguages", "(en)", "-AppleLocale", "en_US"]
        app.launch()
        createIdentity(app)
        guard connectLocalNode(app) else { return }
        openProfile(app)
        let suffix = String(UUID().uuidString.prefix(6))
        let canonical = "\u{E9}cole \(suffix.lowercased())"
        replaceInterest("  E\u{301}COLE \(suffix)  ", in: app)
        XCTAssertTrue(saveDraftBeforePublication(app))

        app.terminate()
        app.launch()
        openProfile(app)
        XCTAssertEqual(interestValue(app), canonical)

        let name = revealEditable(app.textFields["profile-name"], in: app)
        name.tap()
        name.typeText("Unrelated edit\n")
        waitForProfileKeyboardDismissal(app)
        XCTAssertTrue(saveDraftBeforePublication(app))
        app.terminate()
        app.launch()
        openProfile(app)
        XCTAssertEqual(interestValue(app), canonical)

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
        if text.isEmpty {
            guard let value = field.value as? String, !value.isEmpty else {
                return XCTFail("Expected the saved interest before clearing it")
            }
            // This fixture contains one short line. Tapping the empty space below it
            // puts the insertion point at the end of the document.
            let frame = field.frame
            let origin = app.frame.origin
            app.coordinate(withNormalizedOffset: .zero).withOffset(
                CGVector(dx: frame.midX - origin.x, dy: (frame.midY + frame.maxY) / 2 - origin.y)
            ).tap()
            XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 10))
            let deletion = String(repeating: XCUIKeyboardKey.delete.rawValue, count: value.count)
            typeSlowly(deletion, into: field)
            XCTAssertEqual(field.value as? String ?? "", "")
        } else {
            field.tap()
            typeSlowly(text, into: field)
        }
    }

    private func interestValue(_ app: XCUIApplication) -> String {
        revealEditable(app.textViews["profile-interests"], in: app).value as? String ?? ""
    }
}
