import XCTest

@MainActor
final class UpdatesSectionTests: XCTestCase {
    override func setUp() {
        super.setUp()
        continueAfterFailure = false
    }

    func testAboutOffersLocalizedProblemReportingInEnglish() {
        checkReportProblemLabel("Report a problem", language: "en")
    }

    func testAboutOffersLocalizedProblemReportingInRussian() {
        let action = "\u{0421}\u{043e}\u{043e}\u{0431}\u{0449}\u{0438}\u{0442}\u{044c}"
        let problem = "\u{043f}\u{0440}\u{043e}\u{0431}\u{043b}\u{0435}\u{043c}\u{0435}"
        let label = "\(action) \u{043e} \(problem)"
        checkReportProblemLabel(label, language: "ru")
    }

    private func checkReportProblemLabel(_ expected: String, language: String) {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
            "-AppleLanguages", "(\(language))",
        ]
        app.launch()
        createIdentity(app)
        let settings = app.buttons["settings-open"]
        guard ready(settings) else { return }
        settings.tap()
        openSettingsCategory("settings-about", in: app)
        let link = app.descendants(matching: .any)["settings-report-problem"].firstMatch
        reveal(link, in: app)
        XCTAssertEqual(link.label, expected)
    }

    func testUpdatesStayDisabledUntilTheFeedIsPublished() {
        let app = XCUIApplication()
        app.launchArguments = ["--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)"]
        app.launch()
        let create = app.buttons["identity-create"]
        XCTAssertTrue(create.waitForExistence(timeout: 10), app.debugDescription)
        create.tap()
        let settings = app.buttons["settings-open"]
        XCTAssertTrue(settings.waitForExistence(timeout: 10), app.debugDescription)
        settings.tap()
        openSettingsCategory("settings-account", in: app)
        let check = app.buttons["update-check"]
        XCTAssertTrue(
            app.buttons["settings-network"].waitForExistence(timeout: 10), app.debugDescription)
        app.navigationBars.buttons.firstMatch.tap()
        openSettingsCategory("settings-about", in: app)
        reveal(check, in: app)
        XCTAssertTrue(check.exists, app.debugDescription)
        XCTAssertFalse(check.isEnabled)
        XCTAssertTrue(app.staticTexts["update-state"].exists, app.debugDescription)
        app.terminate()
    }
}
