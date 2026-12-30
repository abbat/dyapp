import XCTest

// XCUIApplication is main-actor isolated.
@MainActor
final class ChatsUITests: XCTestCase {
    override func setUp() {
        super.setUp()
        continueAfterFailure = false
    }

    /// A fresh identity has empty lists, and the row counts come without any fetch.
    func testNewIdentityHasEmptyLists() {
        let app = XCUIApplication()
        // Every launch starts with the app lock skipped, so the start screen renders.
        app.launchArguments = ["--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)"]
        app.launch()
        createIdentity(app)
        connectLocalNode(app)
        // Setup goes on to the profile; its back button leads to the Ready screen.
        if app.descendants(matching: .any)["profile-field-gender"].waitForExistence(timeout: 10) {
            app.navigationBars.buttons.element(boundBy: 0).tap()
        }
        reveal(app.buttons["chats-open"], in: app, timeout: 30).tap()

        let empty = app.staticTexts["chats-empty"]
        XCTAssertTrue(empty.waitForExistence(timeout: 10), app.debugDescription)
        let liked = app.buttons["chats-liked"]
        let requests = app.buttons["chats-requests"]
        XCTAssertEqual(liked.value as? String, "0")
        XCTAssertEqual(requests.value as? String, "0")

        liked.tap()
        XCTAssertTrue(
            app.staticTexts["chats-none"].waitForExistence(timeout: 10), app.debugDescription)
        requests.tap()
        XCTAssertTrue(
            app.staticTexts["chats-no-requests"].waitForExistence(timeout: 10), app.debugDescription
        )
        liked.tap()
        XCTAssertFalse(
            app.staticTexts["chats-none"].waitForExistence(timeout: 2),
            "a second tap closes the list")
    }

    /// The DEBUG peer writes first once this identity is listed; the reply reaches it, as its answer shows.
    func testPeerRequestRepliesEditsClearsAndBlocks() {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)", "--ui-test-chat-peer",
            "-AppleLanguages", "(en)", "-AppleLocale", "en_US",
        ]
        app.launch()
        createIdentity(app)
        connectLocalNode(app)
        publishProfile(app)
        app.navigationBars.buttons.element(boundBy: 0).tap()
        reveal(app.buttons["chats-open"], in: app, timeout: 30).tap()

        replyToTheRequest(app)
        XCTAssertTrue(
            shownText("Got your reply", in: app).waitForExistence(timeout: 150),
            app.debugDescription)
        checkEmptyStickerPicker(app)
        menuItem("msg-forward", label: "Forward", opener: "msg-received-menu", in: app).tap()
        let empty = shownText("No other open chats are available.", in: app)
        XCTAssertTrue(empty.waitForExistence(timeout: 30), app.debugDescription)
        app.buttons["forward-cancel"].tap()
        waitGone(empty, in: app)
        editAndDeleteTheReply(app, input: app.textFields["chat-input"])
        nameThePeer(app)
        muteClearAndBlock(app)
        toggleReceiptsAndUnblock(app)
    }

    private func checkEmptyStickerPicker(_ app: XCUIApplication) {
        app.buttons["chat-sticker-picker"].tap()
        let empty = app.staticTexts["chat-sticker-empty"]
        XCTAssertTrue(empty.waitForExistence(timeout: 15), app.debugDescription)
        let cancel = app.buttons["chat-sticker-cancel"]
        let ready = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "exists == true AND enabled == true"), object: cancel)
        XCTAssertEqual(XCTWaiter.wait(for: [ready], timeout: 15), .completed)
        reveal(cancel, in: app, timeout: 15).tap()
        waitGone(empty, in: app)
        XCTAssertTrue(app.textFields["chat-input"].exists)
    }

    func testForwardedTextAndPhotoReachAnIndependentChat() {
        assertForwardedTextAndPhotoReachAnIndependentChat(russian: false)
    }

    func testForwardedTextAndPhotoReachAnIndependentChatInRussian() {
        assertForwardedTextAndPhotoReachAnIndependentChat(russian: true)
    }

    func testLinkDestinationsInEnglish() {
        assertLinkDestinations(language: "en", locale: "en_US")
    }

    func testLinkDestinationsInRussian() {
        assertLinkDestinations(language: "ru", locale: "ru_RU")
    }

    /// The DEBUG peer likes this identity; passing is undone, and liking back opens a chat from the match.
    func testLikeBackFromLikedYouMatchesAndMessageOpensTheChat() {
        let app = openLikedPeer(network: "--ui-test-metered-network", peerPresence: true)
        // Only a drawn photo has this label; the full image then ends the offer to load it.
        let photo = reveal(app.descendants(matching: .any)["view-photo"], in: app)
        let drawn = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "label == 'Photo 1 of 1'"), object: photo)
        XCTAssertEqual(XCTWaiter.wait(for: [drawn], timeout: 60), .completed, app.debugDescription)
        let loadFull = reveal(app.buttons["view-photo-load"], in: app)
        loadFull.tap()
        waitGone(loadFull, in: app)
        waitForOriginalPhoto(photo)

        assertPrivateFavoriteRoundTrip(app)
        assertPrivateNoteRoundTrip(app)
        guard passAndUndo(app) else { return }
        reveal(app.buttons["view-back"], in: app, above: true, fullyVisible: true)
        let like = reveal(app.buttons["view-like"], in: app, fullyVisible: true)
        guard ready(like) else { return }
        like.tap()
        XCTAssertTrue(
            reveal(app.descendants(matching: .any)["view-match"], in: app, timeout: 60, above: true)
                .exists,
            app.debugDescription)
        reveal(app.buttons["view-message-match"], in: app).tap()
        XCTAssertTrue(
            app.textFields["chat-input"].waitForExistence(timeout: 30), app.debugDescription)
        XCTAssertTrue(
            shownText("Active recently", in: app).waitForExistence(timeout: 180),
            app.debugDescription)
        assertForegroundPresenceDelivered(app)
        assertTakingBackTheLikeClosesTheChat(app)
    }

    private func assertTakingBackTheLikeClosesTheChat(_ app: XCUIApplication) {
        reveal(app.buttons["chat-profile"], in: app).tap()
        let unlike = reveal(app.buttons["view-unlike"], in: app, fullyVisible: true)
        guard ready(unlike) else { return }
        unlike.tap()
        let cancel = app.buttons["view-unlike-cancel"]
        guard ready(cancel) else { return }
        let warning = app.staticTexts.matching(
            NSPredicate(format: "label CONTAINS %@", "your copy is erased")
        ).firstMatch
        XCTAssertTrue(warning.exists, app.debugDescription)
        cancel.tap()
        waitGone(cancel, in: app)
        guard ready(unlike) else { return }
        unlike.tap()
        let confirm = app.buttons["view-unlike-confirm"]
        guard ready(confirm) else { return }
        confirm.tap()
        waitGone(unlike, in: app)
        reveal(app.buttons["view-back"], in: app, above: true).tap()
        let closed = app.staticTexts["chat-closed-notice"]
        XCTAssertTrue(closed.waitForExistence(timeout: 30), app.debugDescription)
        XCTAssertFalse(app.textFields["chat-input"].isEnabled)
        XCTAssertFalse(shownText("Foreground presence received", in: app).exists)
    }

    private func passAndUndo(_ app: XCUIApplication) -> Bool {
        // SwiftUI can expose the row before XCTest resolves its native hit point.
        let pass = reveal(app.buttons["view-pass"], in: app, fullyVisible: true, readOnly: true)
        guard tapVisibleControl(pass, in: app) else { return false }
        let undo = reveal(app.buttons["view-unpass"], in: app, fullyVisible: true, readOnly: true)
        guard tapVisibleControl(undo, in: app) else { return false }
        let restored = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "exists == true AND enabled == true"), object: pass)
        let result = XCTWaiter.wait(for: [restored], timeout: 30)
        XCTAssertEqual(result, .completed, app.debugDescription)
        return result == .completed
    }

    func testSharedProfileOpensFromItsCardAndSharesToAChat() {
        assertProfileShare(language: "en", locale: "en_US", sentLabel: "Profile sent.")
    }

    func testReceivedViewsInitiallyEmptyAndSendingDisabled() {
        let app = XCUIApplication()
        app.launchArguments = ["--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)"]
        app.launch()
        createIdentity(app)
        connectLocalNode(app)
        let preview = reveal(app.buttons["profile-preview"], in: app, timeout: 30)
        guard ready(preview) else { return }
        app.navigationBars.buttons.element(boundBy: 0).tap()
        reveal(app.buttons["settings-open"], in: app).tap()
        openSettingsCategory("settings-privacy", in: app)
        let preference = reveal(app.switches["send-profile-views"], in: app)
        guard ready(preference) else { return }
        XCTAssertEqual(preference.value as? String, "0")
        let history = reveal(app.buttons["settings-received-views"], in: app, fullyVisible: true)
        guard ready(history) else { return }
        history.tap()
        let empty = app.staticTexts["received-views-empty"]
        XCTAssertTrue(empty.waitForExistence(timeout: 30))
    }

    func testReceivedViewFromDistinctPeerWhileSendingDisabled() {
        assertReceivedView(language: "en", locale: "en_US")
    }

    func testSharedProfileInRussian() {
        assertProfileShare(
            language: "ru", locale: "ru_RU",
            sentLabel:
                "\u{41F}\u{440}\u{43E}\u{444}\u{438}\u{43B}\u{44C} \u{43E}\u{442}\u{43F}\u{440}\u{430}\u{432}\u{43B}\u{435}\u{43D}."
        )
    }
}

extension ChatsUITests {
    /// From Chats: opens the peer's first message and answers it.
    func replyToTheRequest(
        _ app: XCUIApplication, beforeTyping: (() -> Void)? = nil,
        beforeSending: (() -> Void)? = nil
    ) {
        let requests = app.buttons["chats-requests"]
        XCTAssertTrue(requests.waitForExistence(timeout: 10), app.debugDescription)
        requests.tap()
        let request = app.buttons["request-1"]
        XCTAssertTrue(request.waitForExistence(timeout: 150), app.debugDescription)
        request.tap()
        XCTAssertTrue(
            app.staticTexts["chat-request-notice"].waitForExistence(timeout: 30),
            app.debugDescription)
        XCTAssertTrue(
            shownText("Hello from the peer", in: app).waitForExistence(timeout: 30),
            app.debugDescription)
        beforeTyping?()

        let input = app.textFields["chat-input"]
        guard ready(input) else { return }
        input.tap()
        let keyboard = app.keyboards.firstMatch
        guard keyboard.waitForExistence(timeout: 15) else {
            return XCTFail("Chat keyboard did not open: \(app.debugDescription)")
        }
        typeSlowly("Hello back", into: input)
        let send = app.buttons["chat-send"]
        guard ready(send, timeout: 15, stableFrame: true) else { return }
        XCTAssertEqual(input.value as? String, "Hello back")
        beforeSending?()
        send.tap()
        XCTAssertTrue(
            shownText("Hello back", in: app).waitForExistence(timeout: 30), app.debugDescription)
    }

    /// A local name shows in the chat's head and on its row.
    private func nameThePeer(_ app: XCUIApplication) {
        menuItem("chat-rename", label: "Name this contact", opener: "chat-more", in: app).tap()
        let name = app.textFields["chat-rename-input"]
        XCTAssertTrue(name.waitForExistence(timeout: 10), app.debugDescription)
        name.tap()
        typeSlowly("Riley", into: name)
        app.buttons["chat-rename-save"].tap()
        waitGone(name, in: app)
        XCTAssertTrue(
            shownText("Riley", in: app).waitForExistence(timeout: 30), app.debugDescription)

        app.buttons["chat-back"].tap()
        let row = app.buttons["chat-1"]
        XCTAssertTrue(row.waitForExistence(timeout: 30), app.debugDescription)
        XCTAssertTrue(
            shownText("Riley", in: app).waitForExistence(timeout: 30), app.debugDescription)
        row.tap()
        // The menu's items wait for the history.
        XCTAssertTrue(
            shownText("Hello from the peer", in: app).waitForExistence(timeout: 30),
            app.debugDescription)
    }

    private func muteClearAndBlock(_ app: XCUIApplication) {
        menuItem("chat-safety", label: "Compare safety number", opener: "chat-more", in: app).tap()
        let number = app.staticTexts["safety-number"]
        XCTAssertTrue(number.waitForExistence(timeout: 10), app.debugDescription)
        XCTAssertTrue(app.images["safety-qr"].exists, app.debugDescription)
        app.buttons["safety-done"].tap()
        waitGone(number, in: app)
        menuItem("chat-mute", label: "Mute notifications", opener: "chat-more", in: app).tap()
        // The label follows the stored state.
        menuItem("chat-mute", label: "Unmute notifications", opener: "chat-more", in: app).tap()

        menuItem("chat-clear", label: "Clear chat", opener: "chat-more", in: app).tap()
        let clear = app.buttons["Clear chat"].firstMatch
        XCTAssertTrue(clear.waitForExistence(timeout: 10), app.debugDescription)
        clear.tap()
        waitGone(shownText("Hello from the peer", in: app), in: app)

        menuItem("chat-block", label: "Block", opener: "chat-more", in: app).tap()
        let block = app.buttons["Block"].firstMatch
        XCTAssertTrue(block.waitForExistence(timeout: 10), app.debugDescription)
        block.tap()
        XCTAssertTrue(
            app.staticTexts["chats-blocked-note"].waitForExistence(timeout: 60),
            app.debugDescription)
    }

    func menuItem(
        _ id: String, label: String, opener: String = "msg-menu", in app: XCUIApplication
    ) -> XCUIElement {
        let menu = app.buttons[opener].firstMatch
        // The chat's menu is off while its last action runs.
        XCTAssertEqual(
            XCTWaiter.wait(
                for: [
                    XCTNSPredicateExpectation(
                        predicate: NSPredicate(format: "exists == true AND enabled == true"),
                        object: menu
                    )
                ], timeout: 30), .completed, app.debugDescription)
        menu.tap()
        return openMenuItem(id, label: label, in: app)
    }

    func openMenuItem(_ id: String, label: String, in app: XCUIApplication) -> XCUIElement {
        let item = app.buttons.matching(
            NSPredicate(format: "identifier == %@ OR label == %@", id, label)
        ).firstMatch
        XCTAssertTrue(item.waitForExistence(timeout: 10), app.debugDescription)
        return item
    }

    func createIdentity(_ app: XCUIApplication) {
        let create = app.buttons["identity-create"]
        XCTAssertTrue(create.waitForExistence(timeout: 30), app.debugDescription)
        guard ready(create, stableFrame: true) else { return }
        create.tap()
    }

    func connectLocalNode(_ app: XCUIApplication) {
        XCTContext.runActivity(named: "Loopback bootstrap answer") { _ in
            connectLoopbackEditor(app)
        }
    }
}

@MainActor
extension XCTestCase {
    func publishProfile(_ app: XCUIApplication) {
        // First-run network setup opens the profile itself. Its first control appears
        // ahead of the lazy field rows, which may be outside the initial viewport.
        let profile = app.buttons["profile-photo-add"]
        guard profile.waitForExistence(timeout: 30) else {
            XCTFail("Network setup did not open the profile editor: \(app.debugDescription)")
            return
        }
        let month = app.textFields["profile-birth-month"]
        revealEditable(month, in: app)
        month.tap()
        month.typeText("5\n")
        waitForProfileKeyboardDismissal(app)
        guard saveDraftBeforePublication(app) else { return }
        publish(app)
        let readback = app.descendants(matching: .any).matching(
            identifier: "profile-published-readback"
        ).firstMatch
        // The proof is lowered in UI tests but still has no time limit: a slow one would end in this wait.
        // The readback rows are created only once scrolled into view, so a wait in place can miss them.
        if !reveal(readback, in: app, timeout: 180).exists {
            // Below the fold: the nonce gives the proof's rate, the status row a publish still running.
            _ = reveal(
                app.descendants(matching: .any)["profile-proof-progress"], in: app, timeout: 5)
            XCTFail(app.debugDescription)
        }
    }
}

@MainActor
func launchPublishedOwner(_ app: XCUIApplication) {
    #if IOS_UI_FIXTURES
        app.launchArguments.append("--ui-test-published-owner")
    #endif
    app.launch()
    #if IOS_UI_FIXTURES
        XCTAssertTrue(tapVisibleButton("identity-create", in: app), app.debugDescription)
        XCTAssertTrue(
            app.buttons["settings-open"].waitForExistence(timeout: 60), app.debugDescription)
        XCTAssertTrue(
            app.buttons["chats-open"].waitForExistence(timeout: 60), app.debugDescription)
    #else
        createIdentity(app)
        connectLocalNode(app)
        publishProfile(app)
        app.navigationBars.buttons.firstMatch.tap()
    #endif
}

@MainActor
func waitGone(_ element: XCUIElement, in app: XCUIApplication) {
    let gone = XCTNSPredicateExpectation(
        predicate: NSPredicate(format: "exists == false"), object: element)
    XCTAssertEqual(XCTWaiter.wait(for: [gone], timeout: 60), .completed, app.debugDescription)
}

/// A selectable text may carry its words in its value instead of its label.
@MainActor
func shownText(_ text: String, in app: XCUIApplication) -> XCUIElement {
    app.descendants(matching: .any).matching(
        NSPredicate(format: "label CONTAINS %@ OR value CONTAINS %@", text, text)
    ).firstMatch
}
