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
}
