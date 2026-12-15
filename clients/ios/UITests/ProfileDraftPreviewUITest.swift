import XCTest

extension ProfileUITests {
    func checkSavedPlaceAfterOpeningPreview(
        _ name: String, button: XCUIElement, in app: XCUIApplication
    ) {
        guard ready(button, stableFrame: true) else { return }
        button.tap()
        guard app.navigationBars["Profile preview"].waitForExistence(timeout: 15) else {
            failControl(button, in: app, "Saved profile preview did not open")
            return
        }
        assertSavedPlacePreview(name, in: app)
    }

    func testEmptySavedDraftPreviewPointsBackToTheEditor() {
        let app = unlockedApp()
        app.launchArguments += ["-AppleLanguages", "(en)", "-AppleLocale", "en_US"]
        app.launch()
        createIdentity(app)
        connectLocalNode(app)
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
