import XCTest

extension ChatsUITests {
    func testSafetyCopyAndDeniedCameraKeepTheCurrentContactSheet() {
        let app = openLikedPeer(
            network: "--ui-test-unmetered-network", extra: ["--ui-test-camera-denied"],
            publishedOwnerFixture: true)
        defer { app.terminate() }
        let like = reveal(app.buttons["view-like"], in: app, fullyVisible: true)
        guard ready(like) else { return }
        like.tap()
        let message = app.buttons["view-message-match"]
        guard message.waitForExistence(timeout: 60) else {
            XCTFail("Liking back did not open a matched contact action: \(app.debugDescription)")
            return
        }
        reveal(message, in: app, above: true, fullyVisible: true)
        guard ready(message) else { return }
        message.tap()
        let more = app.buttons["chat-more"]
        guard tapVisibleControl(more, in: app) else { return }
        let safety = openMenuItem("chat-safety", label: "Compare safety number", in: app)
        guard tapVisibleControl(safety, in: app) else { return }
        let number = app.staticTexts["safety-number"]
        XCTAssertTrue(number.waitForExistence(timeout: 10), app.debugDescription)

        reveal(app.buttons["safety-copy"], in: app).tap()
        let confirm = app.buttons.matching(
            NSPredicate(
                format: "identifier == %@ OR (label == %@ AND identifier != %@)",
                "safety-copy-confirm", "Copy safety number", "safety-copy")
        ).firstMatch
        guard ready(confirm) else { return }
        confirm.tap()
        XCTAssertTrue(number.exists)
        reveal(app.buttons["safety-camera"], in: app).tap()
        XCTAssertTrue(
            app.staticTexts["safety-camera-error"].waitForExistence(timeout: 10),
            app.debugDescription)
        XCTAssertFalse(app.staticTexts["safety-scan-result"].exists)
        XCTAssertTrue(number.exists)
        app.buttons["safety-done"].tap()
        waitGone(number, in: app)
    }
}
