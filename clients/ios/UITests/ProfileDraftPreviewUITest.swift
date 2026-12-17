import XCTest

extension ProfileUITests {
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
