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

    func testRevokedComparisonHidesChoicesAndCannotResumeLink() {
        verifyReceiveReviewAndRevoke(
            language: "en", expectedIntro: "Choose a value", divergentDraft: true,
            revokedReview: true)
    }

    private func verifyReceiveReviewAndRevoke(
        language: String, expectedIntro: String, divergentDraft: Bool = false,
        revokedReview: Bool = false
    ) {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--device-passcode", "--ui-test-slot-root=\(UUID().uuidString)",
            "--ui-test-link-auto-approve", "-AppleLanguages", "(\(language))",
            "-AppleLocale", language == "ru" ? "ru_RU" : "en_US",
        ]
        if divergentDraft {
            app.launchArguments += [
                "--ui-test-link-divergent-draft",
                "--ui-test-device-list-evidence", "-UIPreferredContentSizeCategoryName",
                "UICTContentSizeCategoryAccessibilityM",
            ]
        }
        if revokedReview { app.launchArguments.append("--ui-test-link-revoked-review") }
        app.launch()
        createIdentity(app)
        connectLocalNode(app)
        app.navigationBars.buttons.element(boundBy: 0).tap()
        guard openApprovedInvitation(app) else { return }
        if revokedReview {
            verifyRevokedComparison(app)
            return
        }
        verifyAdoptionAndRevoke(
            app, expectedIntro: expectedIntro, divergentDraft: divergentDraft, language: language)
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
        // The selectable invitation code must not intercept the form scroll gesture.
        reveal(
            check, in: app, fullyVisible: true,
            dragAnchor: app.staticTexts["link-receive-waiting"])
        guard ready(check) else { return false }
        check.tap()
        return true
    }

    private func verifyAdoptionAndRevoke(
        _ app: XCUIApplication, expectedIntro: String, divergentDraft: Bool, language: String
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
        if divergentDraft { guard acceptPublishedName(app, language: language) else { return } }
        let resumeReady = app.staticTexts["link-review-resume-ready"]
        let refused = app.staticTexts["link-review-refused"]
        let error = app.staticTexts["link-review-error"]
        let refresh = app.buttons["link-review-refresh"]
        let reviewFinished = XCTNSPredicateExpectation(
            predicate: NSPredicate { _, _ in
                resumeReady.exists || refused.exists || error.exists || refresh.exists
            }, object: app)
        guard XCTWaiter.wait(for: [reviewFinished], timeout: 30) == .completed,
            resumeReady.exists
        else {
            XCTFail(
                "The profile review did not allow resuming the original link: \(app.debugDescription)"
            )
            return
        }
        let resume = reveal(app.buttons["link-review-resume"], in: app, fullyVisible: true)
        guard ready(resume) else { return }
        if divergentDraft {
            captureEvidence(app, control: resume, language: language, state: "link-review-saved")
        }
        resume.tap()
        let activePeer = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "exists == true AND label == %@", linkedPeer),
            object: app.staticTexts["peer-id"])
        guard XCTWaiter.wait(for: [activePeer], timeout: 60) == .completed else {
            XCTFail("Setup did not return to the linked identity: \(app.debugDescription)")
            return
        }
        verifyDeviceListRevocation(app, capture: divergentDraft, language: language)
    }

    private func verifyDeviceListRevocation(
        _ app: XCUIApplication, capture: Bool, language: String
    ) {
        let settings = app.buttons["settings-open"]
        guard ready(settings, timeout: 30) else { return }
        settings.tap()
        openSettingsCategory("settings-account", in: app)
        assertSettingsCollectionCount("settings-devices", count: 2, in: app)
        openSettingsCategory("settings-devices", in: app)
        let other = app.staticTexts["device-other"]
        reveal(other, in: app, readOnly: true)
        let disconnect = app.buttons["device-disconnect"]
        let back = app.buttons["settings-devices-back"]
        if capture {
            reveal(disconnect, in: app, fullyVisible: true)
            captureEvidence(
                app, control: back, language: language, state: "settings-devices-linked")
        }
        // Recheck the live row after capturing the sheet before tapping the destructive action.
        reveal(disconnect, in: app, fullyVisible: true)
        guard ready(disconnect, stableFrame: true) else { return }
        // XCTest can resolve a newly materialized SwiftUI row to an invalid activation point.
        let frame = disconnect.frame
        let origin = app.frame.origin
        app.coordinate(withNormalizedOffset: .zero).withOffset(
            CGVector(dx: frame.midX - origin.x, dy: frame.midY - origin.y)
        ).tap()
        let confirm = app.buttons["device-disconnect-confirm"]
        guard ready(confirm, stableFrame: true) else { return }
        confirm.tap()
        waitGone(other, in: app)
        XCTAssertFalse(app.buttons["device-disconnect"].exists)
        if capture {
            let current = app.staticTexts["device-current"]
            XCTAssertTrue(current.waitForExistence(timeout: 10), app.debugDescription)
            verifyDevicePagerLayout(app)
            reveal(current, in: app, fullyVisible: true, readOnly: true)
            captureEvidence(
                app, control: back, language: language, state: "settings-devices-revoked")
        }
        guard ready(back) else { return }
        back.tap()
        assertSettingsCollectionCount("settings-devices", count: 1, in: app)
        app.terminate()
    }

    private func verifyDevicePagerLayout(_ app: XCUIApplication) {
        let previous = app.buttons["devices-previous"]
        let next = app.buttons["devices-next"]
        reveal(next, in: app, fullyVisible: true, readOnly: true)
        guard previous.exists, next.exists, !previous.frame.isEmpty, !next.frame.isEmpty else {
            return XCTFail("The Devices page controls are missing")
        }
        XCTAssertLessThanOrEqual(previous.frame.maxY, next.frame.minY)
    }

    private func captureEvidence(
        _ app: XCUIApplication, control: XCUIElement, language: String, state: String
    ) {
        guard ready(control) else { return }
        let size = control.value as? String
        XCTAssertEqual(size, "accessibility-medium")
        XCTAssertTrue(!control.frame.isEmpty && app.frame.contains(control.frame))
        let stem = "\(state)-\(language)"
        let image = XCTAttachment(screenshot: app.screenshot())
        image.name = stem
        image.lifetime = .keepAlways
        add(image)
        let locale = language == "ru" ? "ru_RU" : "en_US"
        let geometry = XCTAttachment(
            string: "element=\(control.frame) viewport=\(app.frame) locale=\(locale) "
                + "actualTextSize=\(size ?? "unknown")")
        geometry.name = "\(stem)-geometry"
        geometry.lifetime = .keepAlways
        add(geometry)
    }

    private func verifyRevokedComparison(_ app: XCUIApplication) {
        guard app.staticTexts["link-receive-peer"].waitForExistence(timeout: 30) else {
            return XCTFail("The linked identity was not installed: \(app.debugDescription)")
        }
        let review = reveal(app.buttons["link-receive-review"], in: app, fullyVisible: true)
        guard ready(review) else { return }
        review.tap()
        let choice = app.buttons["link-review-name-remote"]
        guard choice.waitForExistence(timeout: 60) else {
            return XCTFail("The comparison did not show its choices: \(app.debugDescription)")
        }
        guard acceptPublishedName(app, language: "en", capture: false) else { return }

        let refusal = app.staticTexts["link-review-refused"]
        guard refusal.waitForExistence(timeout: 30) else {
            return XCTFail("The comparison did not show the refusal: \(app.debugDescription)")
        }
        XCTAssertTrue(refusal.label.contains("The original device was revoked"))
        let controls = app.buttons.matching(
            NSPredicate(format: "identifier BEGINSWITH %@", "link-review-"))
        XCTAssertEqual(controls.allElementsBoundByIndex.map(\.identifier), ["link-review-close"])
        XCTAssertTrue(app.buttons["link-review-close"].isEnabled)
        XCTAssertFalse(app.buttons["link-receive-continue"].isEnabled)
    }

    private func acceptPublishedName(
        _ app: XCUIApplication, language: String, capture: Bool = true
    ) -> Bool {
        XCTAssertFalse(app.buttons["link-review-resume"].exists)
        let local = reveal(app.buttons["link-review-name-local"], in: app, fullyVisible: true)
        XCTAssertTrue(local.label.contains("Local draft"), app.debugDescription)
        let remote = reveal(app.buttons["link-review-name-remote"], in: app, fullyVisible: true)
        guard ready(remote) else { return false }
        XCTAssertTrue(remote.label.contains("Published owner"), app.debugDescription)
        if capture {
            captureEvidence(app, control: remote, language: language, state: "link-review-compare")
        }
        remote.tap()
        let preview = reveal(app.buttons["link-review-preview"], in: app, fullyVisible: true)
        guard ready(preview) else { return false }
        preview.tap()
        let previewReady = app.staticTexts["link-review-preview-ready"]
        XCTAssertTrue(previewReady.waitForExistence(timeout: 15), app.debugDescription)
        XCTAssertFalse(app.buttons["link-review-resume"].exists)
        let save = reveal(
            app.buttons["link-review-save"], in: app, fullyVisible: true,
            dragAnchor: app.staticTexts["link-review-preview-ready"])
        guard ready(save) else { return false }
        if capture {
            captureEvidence(app, control: save, language: language, state: "link-review-preview")
        }
        save.tap()
        return true
    }
}
