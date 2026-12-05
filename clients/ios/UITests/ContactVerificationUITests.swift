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

    func testRealDevicePublicationRaisesOneNoticeAndClearsTheMark() {
        let app = openLikedPeer(
            network: "--ui-test-unmetered-network", extra: ["--ui-test-peer-new-device"])
        reveal(app.buttons["view-like"], in: app).tap()
        reveal(app.buttons["view-message-match"], in: app, timeout: 60).tap()
        reveal(app.buttons["chat-profile"], in: app).tap()
        let confirm = app.buttons["view-confirm"]
        XCTAssertTrue(confirm.waitForExistence(timeout: 30), app.debugDescription)
        confirm.tap()
        XCTAssertTrue(app.staticTexts["view-verified"].waitForExistence(timeout: 60))
        reveal(app.buttons["view-back"], in: app).tap()

        let notice = app.staticTexts["chat-new-device-notice"]
        XCTAssertTrue(
            reveal(notice, in: app, timeout: 150).exists,
            "the signed device addition did not reach the open chat: \(app.debugDescription)")
        let heading = app.buttons["chat-profile"]
        let unmarked = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "NOT (label CONTAINS %@)", "Verified"), object: heading)
        XCTAssertEqual(XCTWaiter.wait(for: [unmarked], timeout: 30), .completed)

        reveal(app.buttons["chat-new-device-ack"], in: app).tap()
        waitGone(notice, in: app)
        reveal(app.buttons["chat-back"], in: app).tap()
        reveal(app.buttons["chat-1"], in: app).tap()
        let silent = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "exists == false"), object: notice)
        XCTAssertEqual(
            XCTWaiter.wait(for: [silent], timeout: 30), .completed,
            "an acknowledged device change reappeared")
        app.terminate()
    }
}
