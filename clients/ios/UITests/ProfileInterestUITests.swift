import UIKit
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
        addProfileInterest("  E\u{301}COLE \(suffix)  ", in: app)
        pasteInterests(" Jazz, Blues \nBooks; Art", in: app)
        assertInterest("jazz, blues", index: 1, in: app)
        assertInterest("books; art", index: 2, in: app)
        let overLimit = String(repeating: "x", count: 65)
        pasteInterests("valid\n\(overLimit)", in: app)
        XCTAssertTrue(app.staticTexts["profile-interest-error"].waitForExistence(timeout: 10))
        XCTAssertFalse(app.staticTexts["profile-interest-item-3"].exists)
        XCTAssertTrue(saveDraftBeforePublication(app))

        app.terminate()
        app.launch()
        openProfile(app)
        assertInterest(canonical, index: 0, in: app)
        assertInterest("jazz, blues", index: 1, in: app)
        assertInterest("books; art", index: 2, in: app)

        let name = revealEditable(app.textFields["profile-name"], in: app, above: true)
        name.tap()
        name.typeText("Unrelated edit\n")
        waitForProfileKeyboardDismissal(app)
        XCTAssertTrue(saveDraftBeforePublication(app))
        app.terminate()
        app.launch()
        openProfile(app)
        assertInterest(canonical, index: 0, in: app)

        guard removeInterests([canonical, "jazz, blues", "books; art"], in: app) else { return }
        XCTAssertTrue(saveDraftBeforePublication(app))
        app.terminate()
        app.launch()
        openProfile(app)
        _ = revealEditable(app.textFields["profile-interests"], in: app)
        XCTAssertFalse(app.staticTexts["profile-interest-item-0"].exists)
        XCTAssertEqual(
            revealEditable(app.textFields["profile-name"], in: app, above: true).value as? String,
            "Unrelated edit")
        app.terminate()
    }

    private func removeInterests(_ interests: [String], in app: XCUIApplication) -> Bool {
        let first = app.staticTexts["profile-interest-item-0"]
        let remove = app.buttons["profile-interest-remove-0"]
        let editor = app.textFields["profile-interests"]
        for expected in interests {
            // Refocus can leave the collection at its top with the editor far below.
            revealEditable(editor, in: app)
            reveal(remove, in: app, above: true, fullyVisible: true)
            guard ready(remove) else { return false }
            XCTAssertEqual(first.label, expected)
            remove.tap()
        }
        return true
    }

    private func pasteInterests(_ text: String, in app: XCUIApplication) {
        UIPasteboard.general.string = text
        let field = revealEditable(app.textFields["profile-interests"], in: app)
        field.press(forDuration: 1)
        let paste = app.descendants(matching: .any).matching(
            NSPredicate(format: "label == %@", "Paste")
        ).firstMatch
        guard ready(paste, timeout: 10) else { return }
        paste.tap()
    }

    private func assertInterest(_ expected: String, index: Int, in app: XCUIApplication) {
        let row = app.staticTexts["profile-interest-item-\(index)"]
        XCTAssertEqual(reveal(row, in: app).label, expected)
    }
}

@MainActor
func addProfileInterest(_ text: String, in app: XCUIApplication) {
    let field = revealEditable(app.textFields["profile-interests"], in: app)
    field.tap()
    typeSlowly(text, into: field)
    field.typeText(XCUIKeyboardKey.return.rawValue)
    XCTAssertTrue(app.staticTexts["profile-interest-item-0"].waitForExistence(timeout: 10))
}
