import XCTest

#if DEBUG && IOS_UI_FIXTURES
    extension ChatsUITests {
        func testSavedStickerFileImportSurvivesRelaunch() throws {
            let resource = try XCTUnwrap(
                Bundle(for: Self.self).url(forResource: "sticker-pack", withExtension: "tar"))
            let app = XCUIApplication()
            app.launchArguments = [
                "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)", "--ui-test-chat-peer",
                "-AppleLanguages", "(en)", "-AppleLocale", "en_US",
            ]
            app.launchEnvironment["DYAPP_UI_TEST_IMPORT_STICKER_TAR"] =
                try Data(contentsOf: resource).base64EncodedString()
            launchPublishedOwner(app)
            let chats = app.buttons["chats-open"]
            guard ready(chats, timeout: 60) else { return }
            chats.tap()
            replyToTheRequest(app)
            guard openStickerCollection(app) else { return }

            guard pickStickerFile("CollectionValid", in: app) else { return }
            let saved = app.staticTexts["sticker-manager-pack-name"]
            XCTAssertTrue(saved.waitForExistence(timeout: 30), app.debugDescription)
            XCTAssertEqual(saved.label, "Android native cats")

            guard pickStickerFile("CollectionInvalid", in: app) else { return }
            XCTAssertTrue(
                app.staticTexts["sticker-manager-unconfirmed"].waitForExistence(timeout: 30),
                app.debugDescription)
            XCTAssertEqual(saved.label, "Android native cats")

            app.terminate()
            app.launchArguments.removeAll { $0 == "--ui-test-published-owner" }
            app.launchEnvironment.removeValue(forKey: "DYAPP_UI_TEST_IMPORT_STICKER_TAR")
            app.launch()
            guard ready(chats, timeout: 60) else { return }
            chats.tap()
            let chat = app.buttons["chat-1"]
            guard ready(chat, timeout: 30) else { return }
            chat.tap()
            guard openStickerCollection(app) else { return }

            let pack = app.buttons["Android native cats"]
            guard ready(pack, timeout: 30) else { return }
            pack.tap()
            XCTAssertTrue(
                app.buttons["\u{1F63A} Android native cats"].waitForExistence(timeout: 30),
                app.debugDescription)
        }

        private func openStickerCollection(_ app: XCUIApplication) -> Bool {
            let keyboard = app.keyboards.firstMatch
            if keyboard.exists {
                let back = app.buttons["chat-back"]
                guard ready(back) else { return false }
                back.tap()
                let chat = app.buttons["chat-1"]
                guard ready(chat, timeout: 30) else { return false }
                chat.tap()
                waitGone(keyboard, in: app)
            }
            let picker = app.buttons["chat-sticker-picker"]
            guard ready(picker, timeout: 30) else { return false }
            picker.tap()
            return true
        }

        private func pickStickerFile(_ stem: String, in app: XCUIApplication) -> Bool {
            let importButton = reveal(app.buttons["sticker-import"], in: app, fullyVisible: true)
            guard ready(importButton) else { return false }
            importButton.tap()

            let file = app.cells.matching(
                NSPredicate(
                    format: "identifier == %@ OR label BEGINSWITH %@",
                    "\(stem).tar, tar", "\(stem).tar,")
            ).firstMatch
            let local = app.staticTexts["On My iPhone"].firstMatch
            let folder = app.staticTexts["DYApp"].firstMatch
            let browseTab = unselectedBrowseTab(in: app)
            let browseButton = app.buttons["Browse"].firstMatch
            let locations = app.buttons["Locations"].firstMatch
            guard
                let entry = waitForFilePickerElement([
                    browseTab, locations, file, folder, local, browseButton,
                ])
            else {
                XCTFail("No ready document-picker entry: \(app.debugDescription)")
                return false
            }
            if entry == browseTab || entry == browseButton || entry == locations {
                entry.tap()
            }
            if entry != file, entry != folder,
                let location = waitForFilePickerElement([local, folder, file]), location == local
            {
                location.tap()
            }
            if entry != file {
                guard let directory = waitForFilePickerElement([file, folder]) else {
                    XCTFail(
                        "The document picker did not show DYApp or \(stem).tar: \(app.debugDescription)"
                    )
                    return false
                }
                if directory == folder { directory.tap() }
            }
            guard waitForFilePickerElement([file]) != nil else {
                XCTFail("The document picker did not show \(stem).tar: \(app.debugDescription)")
                return false
            }
            file.tap()
            let dismissed = XCTNSPredicateExpectation(
                predicate: NSPredicate(format: "exists == false"), object: file)
            guard XCTWaiter.wait(for: [dismissed], timeout: 15) == .completed else {
                XCTFail("The document picker did not accept \(stem).tar: \(app.debugDescription)")
                return false
            }
            return ready(importButton, timeout: 30)
        }

        private func unselectedBrowseTab(in app: XCUIApplication) -> XCUIElement {
            app.tabBars["DOC.browsingModeTabBar"].buttons.matching(
                NSPredicate(format: "label == %@ AND selected == false", "Browse")
            ).firstMatch
        }

        private func waitForFilePickerElement(_ elements: [XCUIElement]) -> XCUIElement? {
            let ready = { (element: XCUIElement) in
                element.exists && element.isEnabled && element.isHittable
            }
            let visible = XCTNSPredicateExpectation(
                predicate: NSPredicate { _, _ in elements.contains(where: ready) }, object: nil)
            guard XCTWaiter.wait(for: [visible], timeout: 15) == .completed else { return nil }
            return elements.first(where: ready)
        }
    }
#endif
