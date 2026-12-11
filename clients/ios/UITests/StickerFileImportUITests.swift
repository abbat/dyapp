import XCTest

#if DEBUG && IOS_UI_FIXTURES
    extension ChatsUITests {
        func testSavedStickerFileImportSurvivesRelaunch() throws {
            try checkStickerFileImport(language: "en", locale: "en_US")
        }

        func testSavedStickerFileImportSurvivesRelaunchInRussian() throws {
            try checkStickerFileImport(language: "ru", locale: "ru_RU")
        }

        private func checkStickerFileImport(language: String, locale: String) throws {
            let resource = try XCTUnwrap(
                Bundle(for: Self.self).url(forResource: "sticker-pack", withExtension: "tar"))
            let app = XCUIApplication()
            app.launchArguments = [
                "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)", "--ui-test-chat-peer",
                "-AppleLanguages", "(\(language))", "-AppleLocale", locale,
                "--ui-test-sticker-import-evidence",
                "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityM",
            ]
            app.launchEnvironment["DYAPP_UI_TEST_IMPORT_STICKER_TAR"] =
                try Data(contentsOf: resource).base64EncodedString()
            launchPublishedOwner(app)
            let chats = app.buttons["chats-open"]
            guard ready(chats, timeout: 60) else { return }
            chats.tap()
            replyToTheRequest(app)
            guard openStickerCollection(app) else { return }

            guard checkImportOutcomes(in: app) else { return }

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
            guard app.buttons["\u{1F63A} Android native cats"].waitForExistence(timeout: 30) else {
                XCTFail("The reopened pack did not load its sticker: \(app.debugDescription)")
                return
            }
            assertRemovalCanBeCancelledAndConfirmed(in: app, russian: language == "ru")
        }

        private func checkImportOutcomes(in app: XCUIApplication) -> Bool {
            guard pickStickerFile("CollectionValid", in: app) else { return false }
            let saved = app.staticTexts["sticker-manager-pack-name"]
            guard saved.waitForExistence(timeout: 30) else {
                XCTFail("Valid TAR did not appear in saved packs: \(app.debugDescription)")
                return false
            }
            XCTAssertEqual(saved.label, "Android native cats")

            captureImport("sticker-import-saved", element: saved, in: app)
            guard pickStickerFile("CollectionInvalid", in: app) else { return false }
            let unconfirmed = app.staticTexts["sticker-manager-unconfirmed"]
            guard unconfirmed.waitForExistence(timeout: 30) else {
                XCTFail("Invalid TAR did not show the import outcome: \(app.debugDescription)")
                return false
            }
            captureImport("sticker-import-unconfirmed", element: unconfirmed, in: app)
            XCTAssertEqual(saved.label, "Android native cats")
            return true
        }

        private func captureImport(_ name: String, element: XCUIElement, in app: XCUIApplication) {
            reveal(element, in: app, fullyVisible: true, readOnly: true)
            attachStickerState(name, in: app, element: element)
        }

        private func assertRemovalCanBeCancelledAndConfirmed(in app: XCUIApplication, russian: Bool)
        {
            let cancelTitle = russian ? "\u{41e}\u{442}\u{43c}\u{435}\u{43d}\u{430}" : "Cancel"
            let removeTitle =
                russian
                ? "\u{423}\u{434}\u{430}\u{43b}\u{438}\u{442}\u{44c} \u{43d}\u{430}\u{431}\u{43e}\u{440}"
                : "Remove pack"
            let remove = reveal(
                app.buttons["sticker-manager-remove"], in: app, fullyVisible: true)
            let cancel = app.buttons.matching(
                NSPredicate(
                    format: "label == %@ AND identifier != %@", cancelTitle, "chat-sticker-cancel")
            ).firstMatch
            let confirm = app.buttons.matching(
                NSPredicate(
                    format: "label == %@ AND identifier != %@", removeTitle,
                    "sticker-manager-remove")
            ).firstMatch
            let message = app.staticTexts.matching(
                NSPredicate(format: "label MATCHES %@", "(?s).*\\n\\n[0-9a-f]{64}$")
            ).firstMatch
            guard tapVisibleControl(remove, in: app), ready(cancel) else { return }
            guard message.exists else {
                XCTFail("The confirmation does not show the full pack ID: \(app.debugDescription)")
                return
            }
            let original = message.label
            cancel.tap()
            waitGone(cancel, in: app)
            let saved = app.staticTexts["sticker-manager-pack-name"]
            XCTAssertEqual(saved.label, "Android native cats")
            guard tapVisibleControl(remove, in: app), ready(confirm) else { return }
            XCTAssertEqual(message.label, original)
            confirm.tap()
            waitGone(confirm, in: app)
            waitGone(saved, in: app)
            XCTAssertFalse(app.staticTexts["sticker-manager-unconfirmed"].exists)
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
            let (local, navigation) = filePickerNavigation(in: app)
            let folder = app.staticTexts["DYApp"].firstMatch
            guard
                let entry = waitForFilePickerElement(
                    [
                        file, folder, local,
                    ] + navigation)
            else {
                failControl(app, in: app, "No ready document-picker entry")
                return false
            }
            guard
                tapFilePickerLocation(
                    entry, navigation: navigation,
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

        private func filePickerNavigation(
            in app: XCUIApplication
        ) -> (XCUIElement, [XCUIElement]) {
            let browse = NSPredicate(
                format: "label IN %@", ["Browse", "\u{41e}\u{431}\u{437}\u{43e}\u{440}"])
            let local = app.staticTexts.matching(
                NSPredicate(
                    format: "label IN %@",
                    [
                        "On My iPhone", "\u{41d}\u{430} iPhone",
                        "\u{41d}\u{430} \u{43c}\u{43e}\u{451}\u{43c} iPhone",
                    ]
                )
            ).firstMatch
            let tab = app.tabBars["DOC.browsingModeTabBar"].buttons.matching(browse).firstMatch
            let button = app.buttons.matching(browse).firstMatch
            let locations = app.buttons.matching(
                NSPredicate(
                    format: "label IN %@",
                    ["Locations", "\u{41c}\u{435}\u{441}\u{442}\u{430}"]
                )
            ).firstMatch
            return (local, [tab, locations, button])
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
            guard XCTWaiter.wait(for: [visible], timeout: 30) == .completed else { return nil }
            return entry
        }
    }
#endif
