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
            guard saved.waitForExistence(timeout: 30) else {
                XCTFail("Valid TAR did not appear in saved packs: \(app.debugDescription)")
                return
            }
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
            guard ready(importButton, stableFrame: true) else { return false }
            importButton.tap()

            let file = app.cells.matching(
                NSPredicate(
                    format: "identifier == %@ OR label == %@ OR label BEGINSWITH %@",
                    "\(stem).tar, tar", "\(stem).tar", "\(stem).tar,")
            ).firstMatch
            let local = app.staticTexts["On My iPhone"].firstMatch
            let folder = app.staticTexts["DYApp"].firstMatch
            let browseTab = unselectedBrowseTab(in: app)
            let browseButton = app.buttons["Browse"].firstMatch
            let locations = app.buttons["Locations"].firstMatch
            guard
                let entry = waitForFilePickerElement([
                    browseTab, file, folder, local, locations, browseButton,
                ])
            else {
                XCTFail("No ready document-picker entry: \(app.debugDescription)")
                return false
            }
            guard
                tapFilePickerLocation(
                    entry, navigation: [browseTab, browseButton, locations],
                    targets: (file: file, folder: folder, local: local), in: app
                )
            else { return false }
            if entry != file {
                guard let directory = waitForFilePickerElement([file, folder]) else {
                    XCTFail(
                        "The document picker did not show DYApp or \(stem).tar: \(app.debugDescription)"
                    )
                    return false
                }
                if directory == folder {
                    guard tapVisibleControl(directory, in: app) else { return false }
                }
            }
            guard waitForFilePickerElement([file]) != nil else {
                XCTFail("The document picker did not show \(stem).tar: \(app.debugDescription)")
                return false
            }
            guard tapVisibleControl(file, in: app) else { return false }
            // Files and the import result belong to separate transitions.
            waitGone(file, in: app)
            return true
        }

        private func tapFilePickerLocation(
            _ entry: XCUIElement, navigation: [XCUIElement],
            targets: (file: XCUIElement, folder: XCUIElement, local: XCUIElement),
            in app: XCUIApplication
        ) -> Bool {
            if navigation.contains(entry) {
                guard tapVisibleControl(entry, in: app) else { return false }
            }
            if entry != targets.file, entry != targets.folder,
                let location = waitForFilePickerElement([
                    targets.local, targets.folder, targets.file,
                ]),
                location == targets.local
            {
                guard tapVisibleControl(location, in: app) else { return false }
            }
            return true
        }

        private func unselectedBrowseTab(in app: XCUIApplication) -> XCUIElement {
            app.tabBars["DOC.browsingModeTabBar"].buttons.matching(
                NSPredicate(format: "label == %@ AND selected == false", "Browse")
            ).firstMatch
        }

        private func waitForFilePickerElement(_ elements: [XCUIElement]) -> XCUIElement? {
            let ready = { (element: XCUIElement) in
                element.exists && element.isEnabled && !element.frame.isEmpty
            }
            var entry: XCUIElement?
            let visible = XCTNSPredicateExpectation(
                predicate: NSPredicate { _, _ in
                    entry = elements.first(where: ready)
                    return entry != nil
                }, object: nil)
            guard XCTWaiter.wait(for: [visible], timeout: 15) == .completed else { return nil }
            return entry
        }
    }
#endif
