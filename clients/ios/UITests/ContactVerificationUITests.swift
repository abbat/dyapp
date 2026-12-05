import XCTest

extension ChatsUITests {
    func testVerifiedMarkUpdatesChatListAndCanBeRemoved() {
        let app = openLikedPeer(network: "--ui-test-unmetered-network")
        reveal(app.buttons["view-like"], in: app).tap()
        reveal(app.buttons["view-message-match"], in: app, timeout: 60).tap()
        reveal(app.buttons["chat-profile"], in: app).tap()
        let confirm = app.buttons["view-confirm"]
        XCTAssertTrue(confirm.waitForExistence(timeout: 30), app.debugDescription)
        XCTAssertTrue(confirm.isEnabled)
        confirm.tap()
        XCTAssertTrue(app.staticTexts["view-verified"].waitForExistence(timeout: 60))

        reveal(app.buttons["view-back"], in: app).tap()
        let heading = app.buttons["chat-profile"]
        XCTAssertTrue(heading.waitForExistence(timeout: 10))
        let marked = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "label CONTAINS %@", "Verified"), object: heading)
        XCTAssertEqual(XCTWaiter.wait(for: [marked], timeout: 30), .completed)
        reveal(app.buttons["chat-back"], in: app).tap()
        let row = app.buttons["chat-1"]
        XCTAssertTrue(row.waitForExistence(timeout: 10))
        let listed = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "label CONTAINS %@", "Verified"), object: row)
        XCTAssertEqual(XCTWaiter.wait(for: [listed], timeout: 30), .completed)

        row.tap()
        reveal(app.buttons["chat-profile"], in: app).tap()
        let remove = app.buttons["view-unverify"]
        XCTAssertTrue(remove.waitForExistence(timeout: 30), app.debugDescription)
        remove.tap()
        XCTAssertTrue(confirm.waitForExistence(timeout: 30), app.debugDescription)
        XCTAssertTrue(app.staticTexts["view-verification-status"].exists)
        reveal(app.buttons["view-back"], in: app).tap()
        let unmarked = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "NOT (label CONTAINS %@)", "Verified"), object: heading)
        XCTAssertEqual(XCTWaiter.wait(for: [unmarked], timeout: 30), .completed)
        app.terminate()
    }
}
