import XCTest

extension ChatsUITests {
    func testReceivedStickerPackCanBeSavedAndSentBack() throws {
        try checkStickerExchange(language: "en", locale: "en_US")
    }

    func testReceivedStickerPackCanBeSavedAndSentBackInRussian() throws {
        try checkStickerExchange(language: "ru", locale: "ru_RU")
    }

    private func checkStickerExchange(language: String, locale: String) throws {
        let fixture = try XCTUnwrap(
            Bundle(for: Self.self).url(forResource: "sticker-pack", withExtension: "tar"))
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)", "--ui-test-chat-peer",
            "--ui-test-pause-sticker-response", "--ui-test-metered-network",
            "-AppleLanguages", "(\(language))", "-AppleLocale", locale,
            "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityM",
        ]
        app.launchEnvironment["DYAPP_UI_TEST_STICKER_PACK"] = try Data(contentsOf: fixture)
            .base64EncodedString()
        launchPublishedOwner(app)
        let chats = app.buttons["chats-open"]
        guard ready(chats, timeout: 60) else { return }
        chats.tap()
        replyToTheRequest(
            app,
            beforeTyping: {
                self.attachStickerState(
                    "chat-incoming-request", in: app,
                    element: app.staticTexts["chat-request-notice"],
                    viewport: app.frame)
            },
            beforeSending: { self.attachComposerDraft(app, language: language, locale: locale) })

        // Reopen the accepted chat so the reply keyboard cannot clip the sticker controls.
        let back = app.buttons["chat-back"]
        guard ready(back) else { return }
        back.tap()
        let conversation = app.buttons["chat-1"]
        guard ready(conversation, timeout: 30) else { return }
        conversation.tap()
        waitGone(app.keyboards.firstMatch, in: app)

        let received = app.staticTexts["msg-sticker"]
        XCTAssertTrue(received.waitForExistence(timeout: 150), "Peer sticker did not arrive")
        XCTAssertEqual(received.label, "\u{1F63A} Android native cats")
        verifyExpiredSticker(app)
        requestAndSaveStickerPack(app)
        sendSavedSticker(app)
        XCTAssertTrue(
            shownText("Sticker received by peer", in: app).waitForExistence(timeout: 150),
            "Peer did not acknowledge the returned sticker")
        reveal(
            chatMessageText("Hello back", in: app), in: app, above: true, fullyVisible: true,
            readOnly: true)
        editAndDeleteTheReply(app, input: app.textFields["chat-input"], russian: language == "ru") {
            name, message in
            reveal(message, in: app, fullyVisible: true, readOnly: true)
            self.attachStickerState(name, in: app, element: message)
        }
        removeSavedPack(app)
    }

    private func attachComposerDraft(_ app: XCUIApplication, language: String, locale: String) {
        let input = app.textFields["chat-input"].frame
        let send = app.buttons["chat-send"]
        let sendFrame = send.frame
        let keyboard = app.keyboards.firstMatch.frame
        let screen = app.frame
        let composer = input.union(sendFrame)
        let viewport = screen.intersection(
            CGRect(
                x: screen.minX, y: screen.minY, width: screen.width,
                height: keyboard.minY - screen.minY))
        XCTAssertTrue(!keyboard.isEmpty && screen.intersects(keyboard))
        XCTAssertTrue(!input.isEmpty && !sendFrame.isEmpty && viewport.contains(composer))
        let size = send.value as? String ?? "unknown"
        XCTAssertEqual(size, "accessibility-medium")
        let name = "chat-composer-draft-\(language)"
        let screenshot = XCTAttachment(screenshot: app.screenshot())
        screenshot.name = name
        screenshot.lifetime = .keepAlways
        add(screenshot)
        let geometry = XCTAttachment(
            string: "element=\(composer) viewport=\(viewport) input=\(input) send=\(sendFrame) "
                + "keyboard=\(keyboard) locale=\(locale) actualTextSize=\(size)")
        geometry.name = "\(name)-geometry"
        geometry.lifetime = .keepAlways
        add(geometry)
    }

    private func verifyExpiredSticker(_ app: XCUIApplication) {
        XCTAssertTrue(shownText("Sticker media expired", in: app).waitForExistence(timeout: 150))
        let load = app.buttons["msg-sticker-load"]
        reveal(load, in: app).tap()
        let failure = app.staticTexts["msg-sticker-error"]
        XCTAssertTrue(failure.waitForExistence(timeout: 30))
        reveal(failure, in: app, fullyVisible: true)
        attachStickerState("sticker-media-expired", in: app, element: failure)
    }

    private func requestAndSaveStickerPack(_ app: XCUIApplication) {
        let request = app.buttons["msg-sticker-pack-request"]
        XCTAssertTrue(request.waitForExistence(timeout: 30), "Pack request action did not appear")
        reveal(request, in: app).tap()
        let saved = app.staticTexts["msg-sticker-pack-saved"]
        let waiting = app.buttons["msg-sticker-pack-waiting"]
        guard waiting.waitForExistence(timeout: 30) else {
            XCTFail("Pack request never reached waiting")
            return
        }
        reveal(waiting, in: app, fullyVisible: true)
        guard ready(waiting) else { return }
        XCTAssertFalse(saved.exists, "The paused sender has not processed the request")
        attachStickerState("sticker-pack-waiting", in: app, element: waiting)
        guard tapVisibleButton("msg-sticker-pack-waiting", in: app) else { return }
        XCTAssertTrue(saved.waitForExistence(timeout: 150), "Requested pack did not become saved")
        reveal(saved, in: app, fullyVisible: true)
        attachStickerState("sticker-pack-saved", in: app, element: saved)
    }

    private func sendSavedSticker(_ app: XCUIApplication) {
        let picker = app.buttons["chat-sticker-picker"]
        guard ready(picker, timeout: 30) else { return }
        picker.tap()
        let pack = app.buttons["Android native cats"]
        XCTAssertTrue(pack.waitForExistence(timeout: 30), "Saved pack did not appear in the picker")
        reveal(pack, in: app).tap()
        let back = app.buttons["chat-sticker-back-to-recent"]
        guard ready(back) else { return }
        let title = app.staticTexts["chat-sticker-title"]
        XCTAssertTrue(title.exists)
        XCTAssertNotEqual(back.label, title.label)
        back.tap()
        waitGone(back, in: app)
        guard ready(pack, timeout: 30) else { return }
        pack.tap()
        guard ready(back) else { return }
        let sticker = app.buttons["\u{1F63A} Android native cats"]
        XCTAssertTrue(sticker.waitForExistence(timeout: 30), "Sticker missing from saved pack")
        reveal(sticker, in: app)
        attachStickerState("sticker-pack-picker", in: app, element: sticker)
        sticker.tap()
        let queued = app.staticTexts["chat-sticker-queued"]
        let failed = app.staticTexts["chat-sticker-failed"]
        let cancel = app.buttons["chat-sticker-cancel"]
        let finished = XCTNSPredicateExpectation(
            predicate: NSPredicate { _, _ in !cancel.exists || queued.exists || failed.exists },
            object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [finished], timeout: 30), .completed)
        XCTAssertFalse(failed.exists, app.debugDescription)
        if queued.exists {
            guard ready(cancel) else { return }
            cancel.tap()
            waitGone(cancel, in: app)
        }
    }

    private func removeSavedPack(_ app: XCUIApplication) {
        reveal(app.buttons["chat-sticker-picker"], in: app).tap()
        let remove = app.buttons["sticker-manager-remove"]
        reveal(remove, in: app)
        guard ready(remove) else { return }
        attachStickerState("sticker-pack-manager", in: app, element: remove)
        let label = remove.label
        remove.tap()
        let confirm = app.buttons.matching(
            NSPredicate(format: "label == %@ AND identifier != %@", label, "sticker-manager-remove")
        ).firstMatch
        let cancelLabel =
            app.launchArguments.contains("(ru)")
            ? "\u{41E}\u{442}\u{43C}\u{435}\u{43D}\u{430}" : "Cancel"
        let cancel = app.buttons.matching(
            NSPredicate(
                format: "label == %@ AND identifier != %@", cancelLabel, "chat-sticker-cancel")
        ).firstMatch
        guard ready(confirm), ready(cancel) else { return }
        // SHA-256 of manifest.json in the shared cat TAR fixture.
        let packID = "e3ddeae709adbcd3ac05f10b62e1fcaf2a49efcc5ccf4d1bba133aa3ab32e76a"
        let identity = app.staticTexts.matching(NSPredicate(format: "label CONTAINS %@", packID))
            .firstMatch
        XCTAssertTrue(identity.waitForExistence(timeout: 15), "Removal must show the full Pack ID")
        cancel.tap()
        waitGone(confirm, in: app)
        guard ready(remove) else { return }
        remove.tap()
        guard ready(confirm) else { return }
        XCTAssertTrue(identity.waitForExistence(timeout: 15))
        confirm.tap()
        waitGone(remove, in: app)
        XCTAssertTrue(app.buttons["sticker-import"].exists)
    }

    func attachStickerState(
        _ name: String, in app: XCUIApplication, element: XCUIElement, viewport: CGRect? = nil,
        textSizeControl: XCUIElement? = nil
    ) {
        let attachment = XCTAttachment(screenshot: app.screenshot())
        let language = app.launchArguments.contains("(ru)") ? "ru" : "en"
        let locale = language == "ru" ? "ru_RU" : "en_US"
        attachment.name = "\(name)-\(language)"
        attachment.lifetime = .keepAlways
        add(attachment)
        let frame = element.frame
        let viewport = viewport ?? revealViewport(try? app.snapshot())
        XCTAssertTrue(!frame.isEmpty && viewport.intersects(frame))
        let textSize = (textSizeControl ?? element).value as? String ?? "unknown"
        XCTAssertEqual(textSize, "accessibility-medium")
        let geometry = XCTAttachment(
            string:
                "element=\(frame) viewport=\(viewport) locale=\(locale) actualTextSize=\(textSize)"
        )
        geometry.name = "\(name)-\(language)-geometry"
        geometry.lifetime = .keepAlways
        add(geometry)
    }
}
