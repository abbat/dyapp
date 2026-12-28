import XCTest

extension ProfileUITests {
    func assertOrdinaryHideAvailable(_ app: XCUIApplication) {
        let hide = reveal(app.buttons["profile-hide"], in: app)
        XCTAssertTrue(ready(hide), app.debugDescription)
        XCTAssertFalse(app.buttons["search-recovery-action"].exists)
    }

    func testEmptySavedDraftPreviewPointsBackToTheEditor() {
        let app = unlockedApp()
        app.launchArguments += ["-AppleLanguages", "(en)", "-AppleLocale", "en_US"]
        app.launch()
        createIdentity(app)
        guard connectLocalNode(app) else { return }
        openProfile(app)
        guard saveDraftBeforePublication(app) else { return }

        let preview = app.buttons["profile-preview"]
        reveal(preview, in: app, above: true, fullyVisible: true, readOnly: true)
        guard tapVisibleControl(preview, in: app) else { return }
        let guidance = app.staticTexts[
            "This draft has no public details. Go back to edit and save your profile."]
        XCTAssertTrue(guidance.waitForExistence(timeout: 30), app.debugDescription)
    }

    func testHideThenPublishShowsAgain() {
        let app = unlockedApp()
        app.launch()
        createIdentity(app)
        guard connectLocalNode(app) else { return }
        let initialHide = reveal(app.buttons["profile-hide"], in: app)
        XCTAssertFalse(initialHide.isEnabled)
        publishProfile(app)

        let hide = reveal(app.buttons["profile-hide"], in: app, fullyVisible: true)
        guard ready(hide, stableFrame: true) else { return }
        hide.tap()
        let notice = app.staticTexts["profile-hidden-notice"]
        XCTAssertTrue(notice.waitForExistence(timeout: 30), app.debugDescription)
        app.terminate()
        app.launch()
        openProfile(app)
        XCTAssertTrue(notice.waitForExistence(timeout: 30), app.debugDescription)

        publish(app)
        let readback = app.descendants(matching: .any).matching(
            identifier: "profile-published-readback"
        ).firstMatch
        XCTAssertTrue(reveal(readback, in: app, timeout: 180).exists, app.debugDescription)
        XCTAssertFalse(notice.exists)
    }
}
