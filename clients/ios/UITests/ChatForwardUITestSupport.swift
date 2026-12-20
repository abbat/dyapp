import XCTest

extension ChatsUITests {
    func chatMessageText(_ text: String, in app: XCUIApplication) -> XCUIElement {
        let content = NSPredicate(format: "label == %@ OR value == %@", text, text)
        return app.descendants(matching: .any).matching(identifier: "msg-text")
            .matching(content).firstMatch
    }

    func editAndDeleteTheReply(
        _ app: XCUIApplication, input: XCUIElement, russian: Bool = false,
        capture: ((String, XCUIElement) -> Void)? = nil
    ) {
        let editLabel =
            russian ? "\u{418}\u{437}\u{43c}\u{435}\u{43d}\u{438}\u{442}\u{44c}" : "Edit"
        let deleteLabel = russian ? "\u{423}\u{434}\u{430}\u{43b}\u{438}\u{442}\u{44c}" : "Delete"
        menuItem("msg-edit", label: editLabel, in: app).tap()
        XCTAssertTrue(
            app.staticTexts["chat-editing"].waitForExistence(timeout: 10), app.debugDescription)
        input.tap()
        typeSlowly("again", into: input)
        let entered = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "value CONTAINS %@", "again"), object: input)
        guard XCTWaiter.wait(for: [entered], timeout: 15) == .completed,
            let draft = input.value as? String
        else {
            return XCTFail("The edit did not reach the composer")
        }
        let send = app.buttons["chat-send"]
        guard ready(send, timeout: 15, stableFrame: true) else { return }
        send.tap()
        let edited = chatMessageText(draft, in: app)
        guard edited.waitForExistence(timeout: 30) else {
            return XCTFail(
                "The committed message did not match the edited draft: \(app.debugDescription)")
        }
        if capture != nil, !reopenReplyForCapture(app) { return }
        reveal(edited, in: app, fullyVisible: true, readOnly: true)
        capture?("chat-reply-edited", edited)
        reveal(app.buttons["msg-menu"].firstMatch, in: app)
        menuItem("msg-delete", label: deleteLabel, in: app).tap()
        let confirm = app.buttons[deleteLabel].firstMatch
        guard ready(confirm) else { return }
        confirm.tap()
        let deleted = chatMessageText(removedMessage(russian: russian), in: app)
        XCTAssertTrue(deleted.waitForExistence(timeout: 30), app.debugDescription)
        XCTAssertFalse(edited.exists)
        capture?("chat-reply-deleted", deleted)
    }

    private func reopenReplyForCapture(_ app: XCUIApplication) -> Bool {
        let back = app.buttons["chat-back"]
        guard ready(back) else { return false }
        back.tap()
        let conversation = app.buttons["chat-1"]
        guard ready(conversation, timeout: 30) else { return false }
        conversation.tap()
        waitGone(app.keyboards.firstMatch, in: app)
        return true
    }

    private func removedMessage(russian: Bool) -> String {
        if russian {
            return "\u{421}\u{43e}\u{43e}\u{431}\u{449}\u{435}\u{43d}\u{438}\u{435} "
                + "\u{443}\u{434}\u{430}\u{43b}\u{435}\u{43d}\u{43e}"
        }
        return "Message deleted"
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

    private func openIncomingPhoto(
        network: String, evidenceLanguage: String? = nil
    ) -> XCUIApplication? {
        let app = XCUIApplication()
        let language = evidenceLanguage ?? "en"
        let locale = language == "ru" ? "ru_RU" : "en_US"
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)", "--ui-test-chat-forward",
            "-AppleLanguages", "(\(language))", "-AppleLocale", locale, network,
        ]
        if evidenceLanguage != nil {
            app.launchArguments += [
                "--ui-test-forwarding-evidence",
                "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityM",
            ]
        }
        launchPublishedOwner(app)
        let chats = app.buttons["chats-open"]
        guard ready(chats, timeout: 60) else { return nil }
        chats.tap()

        replyToTheRequest(app)
        // The source delivers its photo in this thread. Only forwarding needs a second chat.
        guard evidenceLanguage != nil else { return app }
        guard returnToChatList(app, after: "source reply") else { return nil }
        openForwardDestination(app)
        guard returnToChatList(app, after: "destination reply") else { return nil }

        let photo = evidenceLanguage == "ru" ? "\u{424}\u{43e}\u{442}\u{43e}" : "Photo"
        openForwardChat(photo, in: app)
        return app
    }

    #if DEBUG && IOS_UI_FIXTURES
        func testUnmeteredChatPhotoLoadsInlineWithoutRequest() {
            guard let app = openIncomingPhoto(network: "--ui-test-unmetered-network") else {
                return
            }
            let original = app.images["msg-photo-inline-original"]
            XCTAssertTrue(original.waitForExistence(timeout: 60), "Inline original did not render")
            XCTAssertFalse(app.buttons["msg-photo-viewer-dismiss"].exists)
        }

        func testChatPhotoReevaluatesAfterNetworkCostChange() {
            guard let app = openIncomingPhoto(network: "--ui-test-photo-network-transition") else {
                return
            }
            let preview = app.descendants(matching: .any)["msg-photo-inline-preview"]
            XCTAssertTrue(preview.waitForExistence(timeout: 30))
            reveal(preview, in: app, fullyVisible: true).tap()
            let original = app.images["msg-photo-inline-original"]
            XCTAssertTrue(original.waitForExistence(timeout: 60))
            XCTAssertFalse(app.buttons["msg-photo-viewer-dismiss"].exists)
        }
    #endif

    func assertForwardedTextAndPhotoReachAnIndependentChat(russian: Bool) {
        let language = russian ? "ru" : "en"
        guard
            let app = openIncomingPhoto(
                network: "--ui-test-metered-network", evidenceLanguage: language)
        else { return }
        let forward =
            russian ? "\u{41f}\u{435}\u{440}\u{435}\u{441}\u{43b}\u{430}\u{442}\u{44c}" : "Forward"
        verifyOriginalOpensOnRequest(app)
        menuItem("msg-forward", label: forward, opener: "msg-received-menu", in: app).tap()
        selectForwardTarget(app, capture: true)
        let photoMenu = app.buttons["msg-photo-menu"]
        reveal(photoMenu, in: app, timeout: 150, fullyVisible: true, readOnly: true)
        guard tapVisibleControl(photoMenu, in: app) else { return }
        openMenuItem("msg-forward", label: forward, in: app).tap()
        selectForwardTarget(app)

        guard returnToChatList(app, after: "forwarding") else { return }
        openForwardChat("Forwarded photo received", in: app)
        let prefix =
            russian
            ? "\u{41f}\u{435}\u{440}\u{435}\u{441}\u{43b}\u{430}\u{43d}\u{43e}" : "Forwarded"
        let text = chatMessageText("\(prefix) \u{00B7} Hello from the peer", in: app)
        let photo = app.staticTexts["msg-photo-forwarded"]
        for (name, message) in [("destination-photo", photo), ("destination", text)] {
            let shown = reveal(message, in: app, timeout: 30, fullyVisible: true, readOnly: true)
            XCTAssertTrue(shown.exists, app.debugDescription)
            attachStickerState("chat-forwarding-\(name)", in: app, element: shown)
        }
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
        guard original.waitForExistence(timeout: 60) else {
            return XCTFail("Chat photo original did not render")
        }
        reveal(original, in: app, fullyVisible: true, readOnly: true)
        attachStickerState("chat-photo-original", in: app, element: original)
        let dismiss = reveal(
            app.buttons["msg-photo-viewer-dismiss"], in: app, fullyVisible: true)
        guard ready(dismiss) else { return }
        dismiss.tap()
        waitGone(original, in: app)
    }

    private func returnToChatList(_ app: XCUIApplication, after stage: String) -> Bool {
        let back = app.buttons["chat-back"]
        guard ready(back, stableFrame: true) else { return false }
        back.tap()
        guard back.waitForNonExistence(timeout: 10) else {
            failControl(back, in: app, "Chat did not close after \(stage)")
            return false
        }
        let requests = app.buttons["chats-requests"]
        guard requests.waitForExistence(timeout: 10) else {
            failControl(requests, in: app, "Chat list did not appear after \(stage)")
            return false
        }
        return true
    }

    private func selectForwardTarget(_ app: XCUIApplication, capture: Bool = false) {
        let target = app.buttons.matching(
            NSPredicate(format: "identifier BEGINSWITH %@", "forward-target-")
        )
        .firstMatch
        guard ready(reveal(target, in: app, timeout: 30, fullyVisible: true)) else { return }
        if capture {
            attachStickerState(
                "chat-forwarding-picker", in: app, element: target, viewport: app.frame)
        }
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
        reveal(row, in: app, fullyVisible: true, readOnly: true)
        guard tapVisibleControl(row, in: app) else { return }
        XCTAssertTrue(
            app.textFields["chat-input"].waitForExistence(timeout: 10), app.debugDescription)
    }
}
