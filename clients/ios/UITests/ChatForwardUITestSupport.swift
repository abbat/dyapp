import XCTest

extension ChatsUITests {
    func chatMessageText(_ text: String, in app: XCUIApplication) -> XCUIElement {
        let content = NSPredicate(format: "label == %@ OR value == %@", text, text)
        return app.descendants(matching: .any).matching(identifier: "msg-text")
            .matching(content).firstMatch
    }

    func testChatListPreviewAtAccessibilityTextSize() {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)", "--ui-test-chat-peer",
            "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityM",
        ]
        app.launch()
        createIdentity(app)
        connectLocalNode(app)
        publishProfile(app)
        app.navigationBars.buttons.element(boundBy: 0).tap()
        reveal(app.buttons["chats-open"], in: app, timeout: 30).tap()
        replyToTheRequest(app)
        let preview = "Got your reply"
        XCTAssertTrue(shownText(preview, in: app).waitForExistence(timeout: 150))
        let back = app.buttons["chat-back"]
        guard ready(back) else { return }
        back.tap()

        let row = app.buttons.matching(
            NSPredicate(format: "identifier BEGINSWITH %@ AND label CONTAINS %@", "chat-", preview)
        ).firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 30), app.debugDescription)
        let visible = reveal(row, in: app)
        XCTAssertTrue(visible.isHittable, app.debugDescription)
        XCTAssertGreaterThanOrEqual(visible.frame.minX, app.frame.minX)
        XCTAssertLessThanOrEqual(visible.frame.maxX, app.frame.maxX)
        visible.tap()
        XCTAssertTrue(shownText(preview, in: app).waitForExistence(timeout: 30))
    }

    private func openIncomingPhoto(network: String) -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)", "--ui-test-chat-forward",
            "-AppleLanguages", "(en)", "-AppleLocale", "en_US",
            network,
        ]
        app.launch()
        createIdentity(app)
        connectLocalNode(app)
        publishProfile(app)
        app.navigationBars.buttons.element(boundBy: 0).tap()
        reveal(app.buttons["chats-open"], in: app, timeout: 30).tap()

        replyToTheRequest(app)
        returnToChatList(app)
        openForwardDestination(app)
        returnToChatList(app)

        openForwardChat("Photo", in: app)
        return app
    }

    #if DEBUG && IOS_UI_FIXTURES
        func testUnmeteredChatPhotoLoadsInlineWithoutRequest() {
            let app = openIncomingPhoto(network: "--ui-test-unmetered-network")
            let original = app.images["msg-photo-inline-original"]
            XCTAssertTrue(original.waitForExistence(timeout: 60), "Inline original did not render")
            XCTAssertFalse(app.buttons["msg-photo-viewer-dismiss"].exists)
        }

        func testChatPhotoReevaluatesAfterNetworkCostChange() {
            let app = openIncomingPhoto(network: "--ui-test-photo-network-transition")
            let preview = app.descendants(matching: .any)["msg-photo-inline-preview"]
            XCTAssertTrue(preview.waitForExistence(timeout: 30))
            reveal(preview, in: app, fullyVisible: true).tap()
            let original = app.images["msg-photo-inline-original"]
            XCTAssertTrue(original.waitForExistence(timeout: 60))
            XCTAssertFalse(app.buttons["msg-photo-viewer-dismiss"].exists)
        }
    #endif

    func assertForwardedTextAndPhotoReachAnIndependentChat() {
        let app = openIncomingPhoto(network: "--ui-test-metered-network")
        verifyOriginalOpensOnRequest(app)
        menuItem("msg-forward", label: "Forward", opener: "msg-received-menu", in: app).tap()
        selectForwardTarget(app)
        let photoMenu = app.buttons["msg-photo-menu"]
        reveal(photoMenu, in: app, timeout: 150, fullyVisible: true, readOnly: true)
        guard tapVisibleControl(photoMenu, in: app) else { return }
        openMenuItem("msg-forward", label: "Forward", in: app).tap()
        selectForwardTarget(app)

        returnToChatList(app)
        openForwardChat("Forwarded photo received", in: app)
        XCTAssertTrue(
            shownText("Forwarded \u{00B7} Hello from the peer", in: app).waitForExistence(
                timeout: 30))
        XCTAssertTrue(
            app.staticTexts["msg-photo-forwarded"].waitForExistence(timeout: 30))
    }

    private func verifyOriginalOpensOnRequest(_ app: XCUIApplication) {
        #if DEBUG && IOS_UI_FIXTURES
            let preview = app.images["msg-photo-inline-preview"]
            XCTAssertTrue(preview.waitForExistence(timeout: 30))
            XCTAssertFalse(app.images["msg-photo-inline-original"].exists)
        #endif
        let load = reveal(app.buttons["msg-photo-load"], in: app, fullyVisible: true)
        guard ready(load) else { return }
        load.tap()
        let original = app.descendants(matching: .any)["msg-photo-original"]
        XCTAssertTrue(original.waitForExistence(timeout: 60), "Chat photo original did not render")
        let dismiss = reveal(
            app.buttons["msg-photo-viewer-dismiss"], in: app, fullyVisible: true)
        guard ready(dismiss) else { return }
        dismiss.tap()
        waitGone(original, in: app)
    }

    private func returnToChatList(_ app: XCUIApplication) {
        app.buttons["chat-back"].tap()
        XCTAssertTrue(
            app.buttons["chats-requests"].waitForExistence(timeout: 10), app.debugDescription)
    }

    private func selectForwardTarget(_ app: XCUIApplication) {
        let target = app.buttons.matching(
            NSPredicate(format: "identifier BEGINSWITH %@", "forward-target-")
        )
        .firstMatch
        guard ready(reveal(target, in: app, timeout: 30)) else { return }
        target.tap()
        waitGone(target, in: app)
        let cancel = app.buttons["forward-cancel"]
        if cancel.exists { cancel.tap() }
        waitGone(cancel, in: app)
    }

    private func openForwardDestination(_ app: XCUIApplication) {
        let requests = reveal(app.buttons["chats-requests"], in: app)
        let arrived = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "value != nil AND value != %@", "0"), object: requests)
        XCTAssertEqual(
            XCTWaiter.wait(for: [arrived], timeout: 150), .completed, app.debugDescription)
        if !requests.isSelected { requests.tap() }
        let request = app.buttons.matching(
            NSPredicate(
                format: "identifier BEGINSWITH %@ AND label CONTAINS %@",
                "request-", "Forward destination")
        ).firstMatch
        guard ready(reveal(request, in: app)) else { return }
        request.tap()
        XCTAssertTrue(shownText("Forward destination", in: app).waitForExistence(timeout: 30))
        let input = app.textFields["chat-input"]
        input.tap()
        typeSlowly("Ready to receive a forward", into: input)
        app.buttons["chat-send"].tap()
        XCTAssertTrue(
            shownText("Ready to receive a forward", in: app).waitForExistence(timeout: 30))
    }

    private func openForwardChat(_ preview: String, in app: XCUIApplication) {
        let row = app.buttons.matching(
            NSPredicate(format: "identifier BEGINSWITH %@ AND label CONTAINS %@", "chat-", preview)
        ).firstMatch
        guard row.waitForExistence(timeout: 150) else {
            XCTFail("Chat preview did not appear: \(preview)")
            return
        }
        guard ready(reveal(row, in: app)) else { return }
        row.tap()
    }
}
