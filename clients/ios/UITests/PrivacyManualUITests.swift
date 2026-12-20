import XCTest

@MainActor
func connectPrivacyFixture(_ app: XCUIApplication) -> Bool {
    connectLoopbackEditor(app)
    let editor = app.buttons["profile-photo-add"]
    guard editor.waitForExistence(timeout: 30) else {
        failControl(editor, in: app, "The connected profile editor did not open")
        return false
    }
    app.navigationBars.buttons.firstMatch.tap()
    return ready(app.buttons["settings-open"])
}

@MainActor
final class PrivacyManualUITests: XCTestCase {
    override func setUp() {
        super.setUp()
        continueAfterFailure = false
    }

    func testPrivacyOpensEnglishManualOnlyOnTap() {
        checkManual(language: "en", label: "Your privacy in dyapp", manual: "privacy.md")
    }

    func testPrivacyOpensRussianManualOnlyOnTap() {
        let possessive = "\u{0412}\u{0430}\u{0448}\u{0430}"
        let stem = "\u{043F}\u{0440}\u{0438}\u{0432}\u{0430}\u{0442}"
        let suffix = "\u{043D}\u{043E}\u{0441}\u{0442}\u{044C}"
        let label = "\(possessive) \(stem)\(suffix) \u{0432} dyapp"
        checkManual(language: "ru", label: label, manual: "privacy.ru.md")
    }

    private func checkManual(language: String, label: String, manual: String) {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
            "--ui-test-privacy-manual", "-AppleLanguages", "(\(language))",
        ]
        app.launch()
        defer { app.terminate() }
        createIdentity(app)
        guard connectPrivacyFixture(app) else { return }
        let settings = app.buttons["settings-open"]
        guard ready(settings) else { return }
        settings.tap()
        openSettingsCategory("settings-privacy", in: app)
        let receipts = app.switches["send-read-receipts"].firstMatch
        reveal(receipts, in: app)
        guard ready(receipts) else { return }
        let preference = receipts.value as? String

        let link = app.descendants(matching: .any)["settings-privacy-manual"].firstMatch
        reveal(link, in: app)
        guard ready(link) else { return }
        XCTAssertEqual(link.label, label)
        XCTAssertEqual(link.value as? String ?? "", "")
        link.tap()

        let destination = "https://github.com/abbat/dyapp/blob/main/docs/manuals/\(manual)"
        let opened = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "value == %@", destination), object: link)
        XCTAssertEqual(XCTWaiter.wait(for: [opened], timeout: 10), .completed)
        reveal(receipts, in: app)
        guard ready(receipts) else { return }
        XCTAssertNotNil(preference)
        XCTAssertEqual(receipts.value as? String, preference)
    }
}
