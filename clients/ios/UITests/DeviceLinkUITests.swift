import XCTest

@MainActor
final class DeviceLinkUITests: XCTestCase {
    func testReceiveInstallListsAndRevokesTheOtherDevice() {
        verifyReceiveReviewAndRevoke(language: "en", expectedIntro: "Choose a value")
    }

    func testReceiveReviewInRussian() {
        verifyReceiveReviewAndRevoke(
            language: "ru",
            expectedIntro: "\u{0412}\u{044b}\u{0431}\u{0435}\u{0440}\u{0438}\u{0442}\u{0435}")
    }

    private func verifyReceiveReviewAndRevoke(language: String, expectedIntro: String) {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
            "--ui-test-link-auto-approve", "-AppleLanguages", "(\(language))",
            "-AppleLocale", language == "ru" ? "ru_RU" : "en_US",
        ]
        app.launch()
        createIdentity(app)
        connectLocalNode(app)
        app.navigationBars.buttons.element(boundBy: 0).tap()
        guard openApprovedInvitation(app) else { return }
        verifyAdoptionAndRevoke(app, expectedIntro: expectedIntro)
    }

    private func openApprovedInvitation(_ app: XCUIApplication) -> Bool {
        let settings = app.buttons["settings-open"]
        XCTAssertTrue(settings.waitForExistence(timeout: 10), app.debugDescription)
        settings.tap()
        openSettingsCategory("settings-account", in: app)
        let start = reveal(app.buttons["link-receive-start"], in: app, fullyVisible: true)
        guard ready(start) else { return false }
        start.tap()
        let code = app.staticTexts["link-receive-code"]
        XCTAssertTrue(code.waitForExistence(timeout: 30), app.debugDescription)
        XCTAssertFalse(code.label.isEmpty)
        let check = app.buttons["link-receive-check"]
        let approved = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "exists == true AND enabled == true"), object: check)
        guard XCTWaiter.wait(for: [approved], timeout: 120) == .completed else {
            XCTFail(
                "The paired receiver did not finish its approval step: \(app.debugDescription)")
            return false
        }
        reveal(check, in: app, fullyVisible: true)
        guard ready(check) else { return false }
        check.tap()
        return true
    }

    private func verifyAdoptionAndRevoke(_ app: XCUIApplication, expectedIntro: String) {
        let installed = app.staticTexts["link-receive-peer"]
        XCTAssertTrue(installed.waitForExistence(timeout: 30), app.debugDescription)
        let review = reveal(app.buttons["link-receive-review"], in: app, fullyVisible: true)
        guard ready(review) else { return }
        review.tap()
        let intro = app.staticTexts["link-review-intro"]
        guard intro.waitForExistence(timeout: 60) else {
            XCTFail("The linked profile comparison did not load: \(app.debugDescription)")
            return
        }
        XCTAssertTrue(intro.label.contains(expectedIntro), app.debugDescription)
        for field in ["gender", "birth"] {
            reveal(app.buttons["link-review-\(field)-remote"], in: app).tap()
        }
        let preview = app.buttons["link-review-preview"]
        let enabled = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "enabled == true"), object: preview)
        XCTAssertEqual(XCTWaiter.wait(for: [enabled], timeout: 10), .completed)
        preview.tap()
        let save = app.buttons["link-review-save"]
        XCTAssertTrue(save.waitForExistence(timeout: 10), app.debugDescription)
        save.tap()
        let resume = app.buttons["link-review-resume"]
        XCTAssertTrue(resume.waitForExistence(timeout: 30), app.debugDescription)
        resume.tap()

        let other = app.descendants(matching: .any)["device-other"]
        XCTAssertTrue(other.waitForExistence(timeout: 30), app.debugDescription)
        reveal(app.buttons["device-disconnect"], in: app).tap()
        let confirm = app.buttons["device-disconnect-confirm"]
        XCTAssertTrue(confirm.waitForExistence(timeout: 10), app.debugDescription)
        confirm.tap()
        waitGone(other, in: app)
        XCTAssertFalse(app.buttons["device-disconnect"].exists)
        app.terminate()
    }
}
