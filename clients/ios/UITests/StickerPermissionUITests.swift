#if DEBUG && IOS_UI_FIXTURES
    import XCTest

    extension ChatsUITests {
        func testForgettingSharedPacksRefusesOnlyTheSelectedContactsLateRequest() throws {
            let fixture = try XCTUnwrap(
                Bundle(for: Self.self).url(forResource: "sticker-pack", withExtension: "tar"))
            let app = XCUIApplication()
            app.launchArguments = [
                "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
                "--ui-test-sticker-permission", "-AppleLanguages", "(en)", "-AppleLocale", "en_US",
            ]
            app.launchEnvironment["DYAPP_UI_TEST_STICKER_PACK"] = try Data(contentsOf: fixture)
                .base64EncodedString()
            launchPublishedOwner(app)
            let chats = app.buttons["chats-open"]
            guard ready(chats, timeout: 60) else { return }
            chats.tap()
            replyToTheRequest(app)
            changeStickerPermission(
                app, confirm: false, outcome: "Cancelled contact saved the pack")
            let back = app.buttons["chat-back"]
            guard ready(back) else { return }
            back.tap()
            let requests = app.buttons["chats-requests"]
            guard ready(requests) else { return }
            if requests.isSelected { requests.tap() }
            replyToTheRequest(app)
            changeStickerPermission(
                app, confirm: true, outcome: "Confirmed request refused; first contact retained")
        }

        private func changeStickerPermission(
            _ app: XCUIApplication, confirm: Bool, outcome: String
        ) {
            let prepared = chatMessageText("Sticker permission ready", in: app)
            reveal(prepared, in: app, timeout: 150, fullyVisible: true, readOnly: true)
            XCTAssertTrue(prepared.exists, app.debugDescription)
            let more = app.buttons["chat-more"]
            guard ready(more, stableFrame: true) else { return }
            more.tap()
            let forget = "Forget shared packs"
            let choice = openMenuItem("chat-forget-packs", label: forget, in: app)
            guard ready(choice, timeout: 15) else { return }
            choice.tap()
            let label = confirm ? forget : "Cancel"
            let action = app.buttons.matching(
                NSPredicate(format: "label == %@ AND identifier != %@", label, "chat-forget-packs")
            ).firstMatch
            guard ready(action, timeout: 15) else { return }
            action.tap()
            waitGone(action, in: app)
            guard ready(more, stableFrame: true) else { return }

            let input = app.textFields["chat-input"]
            guard ready(input) else { return }
            input.tap()
            XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 15))
            typeSlowly("Request the sticker pack now", into: input)
            guard tapVisibleButton("chat-send", in: app) else { return }
            if app.keyboards.firstMatch.exists { app.navigationBars.firstMatch.tap() }
            waitForProfileKeyboardDismissal(app)
            let receipt = chatMessageText(outcome, in: app)
            reveal(receipt, in: app, timeout: 150, fullyVisible: true, readOnly: true)
            XCTAssertTrue(receipt.exists, app.debugDescription)
        }
    }
#endif
