import XCTest

extension ChatsUITests {
    func assertLinkDestinations(language: String, locale: String) {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)", "--ui-test-chat-peer",
            "-AppleLanguages", "(\(language))", "-AppleLocale", locale,
            "--ui-test-link-host-evidence",
            "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityM",
        ]
        launchPublishedOwner(app)
        let chats = app.buttons["chats-open"]
        guard ready(chats, timeout: 60) else { return }
        chats.tap()
        replyToTheRequest(app)
        XCTAssertTrue(shownText("Got your reply", in: app).waitForExistence(timeout: 150))

        let input = app.textFields["chat-input"]
        guard ready(input, timeout: 30) else { return }
        input.tap()
        let keyboard = app.keyboards.firstMatch
        XCTAssertTrue(keyboard.waitForExistence(timeout: 15))
        input.typeText("[shown.example](https://xn--bcher-kva.example/)")
        let send = app.buttons["chat-send"]
        guard ready(send, timeout: 15, stableFrame: true) else { return }
        send.tap()

        let expected = "xn--bcher-kva.example (b\u{FC}cher.example)"
        let hosts = app.staticTexts.matching(identifier: "chat-link-hosts")
            .matching(NSPredicate(format: "label == %@", expected))
            .firstMatch
        guard hosts.waitForExistence(timeout: 30) else {
            return XCTFail("The sent message did not show its destination: \(app.debugDescription)")
        }
        let back = app.buttons["chat-back"]
        guard ready(back) else { return }
        back.tap()
        waitGone(input, in: app)
        let chat = app.buttons["chat-1"]
        guard ready(chat, timeout: 30) else { return }
        chat.tap()
        waitGone(keyboard, in: app)
        guard hosts.waitForExistence(timeout: 30) else {
            return XCTFail(
                "The reopened chat did not show its destination: \(app.debugDescription)")
        }
        let visible = reveal(hosts, in: app, fullyVisible: true, readOnly: true)
        attachStickerState("chat-link-hosts", in: app, element: visible)
    }
}
