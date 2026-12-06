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
        field.tap()
        if text.isEmpty {
            field.press(forDuration: 1)
            let selectAll = app.descendants(matching: .any)["Select All"].firstMatch
            guard ready(selectAll) else { return }
            selectAll.tap()
            field.typeText(XCUIKeyboardKey.delete.rawValue)
            XCTAssertEqual(field.value as? String ?? "", "")
        } else {
            typeSlowly(text, into: field)
        }
    }

    private func interestValue(_ app: XCUIApplication) -> String {
        revealEditable(app.textViews["profile-interests"], in: app).value as? String ?? ""
    }
}
