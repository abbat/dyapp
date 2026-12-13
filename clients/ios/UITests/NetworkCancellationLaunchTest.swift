import XCTest

extension LaunchTests {
    func testCancelRetryAndRestartKeepDraft() {
        let app = unlockedApp()
        app.launchArguments.append("--ui-test-hold-network-check")
        app.launch()
        createIdentityFromLaunchScreen(app)
        openNetwork(app)
        let save = app.buttons["network-save"]
        XCTAssertEqual(
            XCTWaiter.wait(
                for: [
                    XCTNSPredicateExpectation(
                        predicate: NSPredicate(format: "enabled == true"), object: save
                    )
                ], timeout: 10), .completed)
        let rows = app.textViews["network-bootstrap"]
        rows.tap()
        typeSlowly("127.0.0.1:33447", into: rows)
        reveal(app.buttons["network-check"], in: app).tap()
        let cancel = reveal(app.buttons["network-cancel"], in: app, fullyVisible: true)
        let cancellable = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "value == %@ AND enabled == true", "ready"),
            object: cancel)
        guard XCTWaiter.wait(for: [cancellable], timeout: 15) == .completed else {
            return XCTFail("The network session did not become ready for cancellation")
        }
        cancel.tap()
        guard waitForCancelledCheck(in: app) else { return }
        let retry = app.buttons["network-check"]
        XCTAssertEqual(retry.label, "Retry connection")
        retry.tap()
        let result = app.descendants(matching: .any)["network-row-0"]
        XCTAssertTrue(reveal(result, in: app, timeout: 15).exists)
        XCTAssertTrue(result.label.contains("Unreachable"), result.label)
        XCTAssertFalse(reveal(app.buttons["network-continue"], in: app).isEnabled)

        app.terminate()
        app.launch()
        openNetwork(app)
        XCTAssertEqual(
            XCTWaiter.wait(
                for: [
                    XCTNSPredicateExpectation(
                        predicate: NSPredicate(format: "enabled == true"),
                        object: app.buttons["network-save"]
                    )
                ], timeout: 10), .completed)
        XCTAssertEqual(app.textViews["network-bootstrap"].value as? String, "127.0.0.1:33447")
        app.terminate()
    }

    private func waitForCancelledCheck(in app: XCUIApplication) -> Bool {
        let status = reveal(app.staticTexts["network-check-status"], in: app)
        let cancelled = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "label CONTAINS %@", "Check cancelled"),
            object: status)
        let result = XCTWaiter.wait(for: [cancelled], timeout: 15)
        XCTAssertEqual(result, .completed, app.debugDescription)
        return result == .completed
    }
}
