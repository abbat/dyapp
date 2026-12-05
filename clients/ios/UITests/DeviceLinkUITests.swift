import XCTest

@MainActor
final class DeviceLinkUITests: XCTestCase {
    func testReceiveInstallListsAndRevokesTheOtherDevice() {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
            "--ui-test-link-auto-approve", "-AppleLanguages", "(en)", "-AppleLocale", "en_US",
        ]
        app.launch()
        createIdentity(app)
        connectLocalNode(app)
        app.navigationBars.buttons.element(boundBy: 0).tap()
        let settings = app.buttons["settings-open"]
        XCTAssertTrue(settings.waitForExistence(timeout: 10), app.debugDescription)
        settings.tap()
        let start = reveal(app.buttons["link-receive-start"], in: app, fullyVisible: true)
        guard ready(start) else { return }
        start.tap()
        let code = app.staticTexts["link-receive-code"]
        XCTAssertTrue(code.waitForExistence(timeout: 30), app.debugDescription)
        XCTAssertFalse(code.label.isEmpty)
        reveal(app.buttons["link-receive-check"], in: app).tap()
        let installed = app.staticTexts["link-receive-peer"]
        XCTAssertTrue(installed.waitForExistence(timeout: 30), app.debugDescription)
        reveal(app.buttons["link-receive-continue"], in: app).tap()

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
