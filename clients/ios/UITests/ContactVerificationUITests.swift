import XCTest

extension ChatsUITests {
    private func openMatchedChat(_ app: XCUIApplication) -> Bool {
        let like = reveal(app.buttons["view-like"], in: app, fullyVisible: true)
        guard ready(like) else { return false }
        like.tap()

        let match = app.descendants(matching: .any)["view-match"]
        reveal(match, in: app, timeout: 60, above: true, readOnly: true)
        guard match.exists else { return false }
        let message = reveal(app.buttons["view-message-match"], in: app, fullyVisible: true)
        guard ready(message) else { return false }
        message.tap()
        return true
    }

    func testVerifiedMarkUpdatesChatListAndCanBeRemoved() {
        let app = openLikedPeer(network: "--ui-test-unmetered-network")
        guard openMatchedChat(app) else { return }
        reveal(app.buttons["chat-profile"], in: app).tap()
        let confirm = reveal(app.buttons["view-confirm"], in: app)
        guard ready(confirm) else { return }
        confirm.tap()
        XCTAssertTrue(app.staticTexts["view-verified"].waitForExistence(timeout: 60))

        reveal(app.buttons["view-back"], in: app, above: true).tap()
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
        let remove = reveal(app.buttons["view-unverify"], in: app, fullyVisible: true)
        guard ready(remove) else { return }
        remove.tap()
        let removed = XCTNSPredicateExpectation(
            predicate: NSPredicate(
                format: "exists == true AND label == %@", "Verified mark removed."),
            object: app.staticTexts["view-verification-status"])
        guard XCTWaiter.wait(for: [removed], timeout: 30) == .completed else {
            XCTFail("Removing the verified mark did not complete: \(app.debugDescription)")
            return
        }
        reveal(app.buttons["view-back"], in: app, above: true).tap()
        let unmarked = XCTNSPredicateExpectation(
            predicate: NSPredicate(
                format: "exists == true AND NOT (label CONTAINS %@)", "Verified"),
            object: heading)
        XCTAssertEqual(XCTWaiter.wait(for: [unmarked], timeout: 30), .completed)
        app.terminate()
    }

    func testRealDevicePublicationRaisesOneNoticeAndClearsTheMark() {
        let app = openLikedPeer(
            network: "--ui-test-unmetered-network", extra: ["--ui-test-peer-new-device"])
        guard openMatchedChat(app) else { return }
        reveal(app.buttons["chat-profile"], in: app).tap()
        let confirm = reveal(app.buttons["view-confirm"], in: app)
        guard ready(confirm) else { return }
        confirm.tap()
        XCTAssertTrue(app.staticTexts["view-verified"].waitForExistence(timeout: 60))
        reveal(app.buttons["view-back"], in: app, above: true).tap()

        let notice = app.staticTexts["chat-new-device-notice"]
        guard notice.waitForExistence(timeout: 150) else {
            XCTFail(
                "The signed device addition did not reach the open chat: \(app.debugDescription)")
            return
        }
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
