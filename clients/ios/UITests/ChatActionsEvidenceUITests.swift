import XCTest

extension ChatsUITests {
    private struct ChatActionLabels {
        let russian: Bool
        var rename: String {
            russian
                ? "\u{41d}\u{430}\u{437}\u{432}\u{430}\u{442}\u{44c} \u{43a}\u{43e}\u{43d}\u{442}\u{430}\u{43a}\u{442}"
                : "Name this contact"
        }
        var mute: String {
            russian
                ? "\u{41e}\u{442}\u{43a}\u{43b}\u{44e}\u{447}\u{438}\u{442}\u{44c} \u{443}\u{432}\u{435}\u{434}\u{43e}\u{43c}\u{43b}\u{435}\u{43d}\u{438}\u{44f}"
                : "Mute notifications"
        }
        var muted: String {
            russian
                ? "\u{411}\u{435}\u{437} \u{443}\u{432}\u{435}\u{434}\u{43e}\u{43c}\u{43b}\u{435}\u{43d}\u{438}\u{439}"
                : "Muted"
        }
        var clear: String {
            russian
                ? "\u{41e}\u{447}\u{438}\u{441}\u{442}\u{438}\u{442}\u{44c} \u{43f}\u{435}\u{440}\u{435}\u{43f}\u{438}\u{441}\u{43a}\u{443}"
                : "Clear chat"
        }
        var clearConfirm: String {
            russian ? "\u{41e}\u{447}\u{438}\u{441}\u{442}\u{438}\u{442}\u{44c}" : "Clear chat"
        }
        var cleared: String {
            russian
                ? "\u{41f}\u{435}\u{440}\u{435}\u{43f}\u{438}\u{441}\u{43a}\u{430} \u{43e}\u{447}\u{438}\u{449}\u{435}\u{43d}\u{430} \u{43d}\u{430} \u{44d}\u{442}\u{43e}\u{43c} \u{443}\u{441}\u{442}\u{440}\u{43e}\u{439}\u{441}\u{442}\u{432}\u{435}"
                : "Chat cleared on this device"
        }
        var block: String {
            russian
                ? "\u{417}\u{430}\u{431}\u{43b}\u{43e}\u{43a}\u{438}\u{440}\u{43e}\u{432}\u{430}\u{442}\u{44c}"
                : "Block"
        }
        var pending: String {
            russian
                ? "\u{427}\u{435}\u{43b}\u{43e}\u{432}\u{435}\u{43a} \u{437}\u{430}\u{431}\u{43b}\u{43e}\u{43a}\u{438}\u{440}\u{43e}\u{432}\u{430}\u{43d} \u{43d}\u{430} \u{44d}\u{442}\u{43e}\u{43c} \u{443}\u{441}\u{442}\u{440}\u{43e}\u{439}\u{441}\u{442}\u{432}\u{435}. \u{427}\u{442}\u{43e}\u{431}\u{44b} \u{43e}\u{442}\u{43e}\u{437}\u{432}\u{430}\u{442}\u{44c} \u{435}\u{433}\u{43e} \u{442}\u{43e}\u{43a}\u{435}\u{43d}\u{44b}, \u{43f}\u{43e}\u{434}\u{43a}\u{43b}\u{44e}\u{447}\u{438}\u{442}\u{435}\u{441}\u{44c} \u{43a} \u{441}\u{435}\u{442}\u{438} \u{438} \u{43f}\u{43e}\u{432}\u{442}\u{43e}\u{440}\u{438}\u{442}\u{435} \u{43e}\u{442}\u{437}\u{44b}\u{432} \u{432} \u{43d}\u{430}\u{441}\u{442}\u{440}\u{43e}\u{439}\u{43a}\u{430}\u{445}."
                : "Blocked on this device. To revoke their network tokens, connect to the network and retry in Settings."
        }
        var details: String {
            russian
                ? "\u{41f}\u{43e}\u{434}\u{440}\u{43e}\u{431}\u{43d}\u{43e}\u{441}\u{442}\u{438}"
                : "Details"
        }
    }

    func testChatActionsEvidenceInEnglish() {
        checkChatActionsEvidence(language: "en", locale: "en_US")
    }

    func testChatActionsEvidenceInRussian() {
        checkChatActionsEvidence(language: "ru", locale: "ru_RU")
    }

    private func checkChatActionsEvidence(language: String, locale: String) {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)", "--ui-test-chat-peer",
            "--ui-test-chat-actions-evidence", "-AppleLanguages", "(\(language))",
            "-AppleLocale", locale,
            "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityM",
        ]
        launchPublishedOwner(app)
        let chats = app.buttons["chats-open"]
        guard ready(chats, timeout: 60) else { return }
        chats.tap()
        replyToTheRequest(app)
        XCTAssertTrue(shownText("Got your reply", in: app).waitForExistence(timeout: 150))
        let labels = ChatActionLabels(russian: language == "ru")
        guard captureNamedAndMutedChat(app, labels: labels) else { return }
        captureClearedAndBlockedChat(app, labels: labels)
    }

    private func captureNamedAndMutedChat(_ app: XCUIApplication, labels: ChatActionLabels) -> Bool
    {
        menuItem("chat-rename", label: labels.rename, opener: "chat-more", in: app).tap()
        let input = app.textFields["chat-rename-input"]
        guard ready(input) else { return false }
        input.tap()
        typeSlowly("Riley", into: input)
        let save = app.buttons["chat-rename-save"]
        guard ready(save) else { return false }
        save.tap()
        waitGone(input, in: app)

        let mute = menuItem("chat-mute", label: labels.mute, opener: "chat-more", in: app)
        guard ready(mute, stableFrame: true) else { return false }
        mute.tap()
        let back = app.buttons["chat-back"]
        guard ready(back) else { return false }
        back.tap()
        let row = app.buttons.matching(identifier: "chat-1").matching(
            NSPredicate(format: "label CONTAINS %@ AND label CONTAINS %@", "Riley", labels.muted)
        ).firstMatch
        guard row.waitForExistence(timeout: 30) else {
            XCTFail("The chat list did not show the new name and mute state")
            return false
        }
        guard ready(reveal(row, in: app, fullyVisible: true)) else { return false }
        attachStickerState("chat-actions-named-muted", in: app, element: row)
        row.tap()
        let reopened = shownText("Got your reply", in: app).waitForExistence(timeout: 30)
        XCTAssertTrue(reopened, app.debugDescription)
        return reopened
    }

    private func captureClearedAndBlockedChat(_ app: XCUIApplication, labels: ChatActionLabels) {
        menuItem("chat-clear", label: labels.clear, opener: "chat-more", in: app).tap()
        let clear = app.buttons[labels.clearConfirm].firstMatch
        guard ready(clear) else { return }
        clear.tap()
        let status = app.staticTexts.matching(identifier: "chat-status")
            .matching(NSPredicate(format: "label == %@", labels.cleared)).firstMatch
        guard status.waitForExistence(timeout: 30) else {
            return XCTFail("The chat did not report clearing: \(app.debugDescription)")
        }
        waitGone(shownText("Got your reply", in: app), in: app)
        attachStickerState(
            "chat-actions-cleared", in: app, element: status, viewport: app.frame,
            textSizeControl: app.buttons["chat-send"])

        menuItem("chat-block", label: labels.block, opener: "chat-more", in: app).tap()
        let block = app.buttons[labels.block].firstMatch
        guard ready(block) else { return }
        block.tap()
        let note = app.staticTexts["chats-blocked-note"]
        guard note.waitForExistence(timeout: 60) else {
            return XCTFail("The block outcome did not appear: \(app.debugDescription)")
        }
        reveal(note, in: app, fullyVisible: true, readOnly: true)
        XCTAssertEqual(note.label, labels.pending)
        attachStickerState("chat-actions-blocked", in: app, element: note)
        let diagnostic = app.staticTexts["chats-blocked-details"]
        XCTAssertFalse(diagnostic.exists)
        let disclosure = app.buttons[labels.details].firstMatch
        reveal(disclosure, in: app).tap()
        XCTAssertTrue(diagnostic.waitForExistence(timeout: 10))
        XCTAssertEqual(diagnostic.label, "Fixture: revocation not acknowledged")
    }
}
