import XCTest

@MainActor
final class DeviceLinkUITests: XCTestCase {
    override func setUp() {
        super.setUp()
        continueAfterFailure = false
    }

    func testReceiveInstallListsAndRevokesTheOtherDevice() {
        verifyReceiveReviewAndRevoke(language: "en", expectedIntro: "Choose a value")
    }

    func testReceiveReviewInEnglish() {
        verifyReceiveReviewAndRevoke(
            language: "en", expectedIntro: "Choose a value", divergentDraft: true)
    }

    func testReceiveReviewInRussian() {
        verifyReceiveReviewAndRevoke(
            language: "ru",
            expectedIntro: "\u{0412}\u{044b}\u{0431}\u{0435}\u{0440}\u{0438}\u{0442}\u{0435}",
            divergentDraft: true)
    }

    private func verifyReceiveReviewAndRevoke(
        language: String, expectedIntro: String, divergentDraft: Bool = false
    ) {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
            "--ui-test-link-auto-approve", "-AppleLanguages", "(\(language))",
            "-AppleLocale", language == "ru" ? "ru_RU" : "en_US",
        ]
        if divergentDraft { app.launchArguments.append("--ui-test-link-divergent-draft") }
        app.launch()
        createIdentity(app)
        connectLocalNode(app)
        app.navigationBars.buttons.element(boundBy: 0).tap()
        guard openApprovedInvitation(app) else { return }
        verifyAdoptionAndRevoke(app, expectedIntro: expectedIntro, divergentDraft: divergentDraft)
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

    private func verifyAdoptionAndRevoke(
        _ app: XCUIApplication, expectedIntro: String, divergentDraft: Bool
    ) {
        let installed = app.staticTexts["link-receive-peer"]
        XCTAssertTrue(installed.waitForExistence(timeout: 30), app.debugDescription)
        let linkedPeer = installed.label
        let review = reveal(app.buttons["link-receive-review"], in: app, fullyVisible: true)
        guard ready(review) else { return }
        review.tap()
        let intro = app.staticTexts["link-review-intro"]
        guard intro.waitForExistence(timeout: 60) else {
            XCTFail("The linked profile comparison did not load: \(app.debugDescription)")
            return
        }
        XCTAssertTrue(intro.label.contains(expectedIntro), app.debugDescription)
        if divergentDraft { guard acceptPublishedName(app) else { return } }
        let resume = reveal(app.buttons["link-review-resume"], in: app, fullyVisible: true)
        guard ready(resume) else { return }
        resume.tap()
        let activePeer = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "exists == true AND label == %@", linkedPeer),
            object: app.staticTexts["peer-id"])
        guard XCTWaiter.wait(for: [activePeer], timeout: 60) == .completed else {
            XCTFail("Setup did not return to the linked identity: \(app.debugDescription)")
            return
        }
        let settings = app.buttons["settings-open"]
        guard ready(settings, timeout: 30) else { return }
        settings.tap()
        openSettingsCategory("settings-account", in: app)
        assertSettingsCollectionCount("settings-devices", count: 2, in: app)
        openSettingsCategory("settings-devices", in: app)
        let other = app.staticTexts["device-other"]
        reveal(other, in: app, readOnly: true)
        let disconnect = reveal(
            app.buttons["device-disconnect"], in: app, fullyVisible: true)
        guard ready(disconnect) else { return }
        disconnect.tap()
        let confirm = app.buttons["device-disconnect-confirm"]
        guard ready(confirm) else { return }
        confirm.tap()
        waitGone(other, in: app)
        XCTAssertFalse(app.buttons["device-disconnect"].exists)
        app.buttons["settings-devices-back"].tap()
        assertSettingsCollectionCount("settings-devices", count: 1, in: app)
        app.terminate()
    }

    private func acceptPublishedName(_ app: XCUIApplication) -> Bool {
        let local = reveal(app.buttons["link-review-name-local"], in: app, fullyVisible: true)
        XCTAssertTrue(local.label.contains("Local draft"), app.debugDescription)
        let remote = reveal(app.buttons["link-review-name-remote"], in: app, fullyVisible: true)
        guard ready(remote) else { return false }
        XCTAssertTrue(remote.label.contains("Published owner"), app.debugDescription)
        remote.tap()
        let preview = reveal(app.buttons["link-review-preview"], in: app, fullyVisible: true)
        guard ready(preview) else { return false }
        preview.tap()
        let save = reveal(app.buttons["link-review-save"], in: app, fullyVisible: true)
        guard ready(save) else { return false }
        save.tap()
        return true
    }
}
