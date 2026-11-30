import XCTest

extension ChatsUITests {
    func testReceivedStickerPackCanBeSavedAndSentBack() throws {
        let fixture = try XCTUnwrap(
            Bundle(for: Self.self).url(forResource: "sticker-pack", withExtension: "tar"))
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)", "--ui-test-chat-peer",
        ]
        app.launchEnvironment["DYAPP_UI_TEST_STICKER_PACK"] = try Data(contentsOf: fixture)
            .base64EncodedString()
        app.launch()
        createIdentity(app)
        connectLocalNode(app)
        publishProfile(app)
        app.navigationBars.buttons.element(boundBy: 0).tap()
        reveal(app.buttons["chats-open"], in: app, timeout: 30).tap()
        replyToTheRequest(app)

        let received = app.staticTexts["msg-sticker"]
        XCTAssertTrue(received.waitForExistence(timeout: 150), app.debugDescription)
        XCTAssertEqual(received.label, "\u{1F63A} Android native cats")
        let request = app.buttons["msg-sticker-pack-request"]
        XCTAssertTrue(request.waitForExistence(timeout: 30), app.debugDescription)
        reveal(request, in: app).tap()
        XCTAssertTrue(app.staticTexts["msg-sticker-pack-saved"].waitForExistence(timeout: 150))
        sendSavedSticker(app)
        XCTAssertTrue(
            shownText("Sticker received by peer", in: app).waitForExistence(timeout: 150),
            app.debugDescription)
        removeSavedPack(app)
    }

    private func sendSavedSticker(_ app: XCUIApplication) {
        reveal(app.buttons["chat-sticker-picker"], in: app).tap()
        for label in ["Android native cats", "\u{1F63A} Android native cats"] {
            let choice = app.buttons[label]
            XCTAssertTrue(choice.waitForExistence(timeout: 30), app.debugDescription)
            reveal(choice, in: app).tap()
        }
    }

    private func removeSavedPack(_ app: XCUIApplication) {
        app.navigationBars.buttons.element(boundBy: 0).tap()
        app.navigationBars.buttons.element(boundBy: 0).tap()
        reveal(app.buttons["settings-open"], in: app).tap()
        let remove = app.buttons["sticker-manager-remove"]
        reveal(remove, in: app)
        guard ready(remove) else { return }
        let label = remove.label
        remove.tap()
        let confirm = app.buttons.matching(
            NSPredicate(format: "label == %@ AND identifier != %@", label, "sticker-manager-remove")
        ).firstMatch
        guard ready(confirm) else { return }
        confirm.tap()
        waitGone(remove, in: app)
        XCTAssertTrue(app.buttons["sticker-import"].exists)
    }
}
