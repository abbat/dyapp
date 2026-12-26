import XCTest

#if IOS_UI_FIXTURES
    extension ProfileUITests {
        func testPublishedProfileEvidenceInEnglish() {
            capturePublishedProfile(language: "en", locale: "en_US")
        }

        func testPublishedProfileEvidenceInRussian() {
            capturePublishedProfile(language: "ru", locale: "ru_RU")
        }

        private func capturePublishedProfile(language: String, locale: String) {
            let app = unlockedApp()
            let base = app.launchArguments
            app.launchArguments = base + ["-AppleLanguages", "(en)", "-AppleLocale", "en_US"]
            app.launch()
            createIdentity(app)
            guard connectLocalNode(app) else { return }
            app.terminate()
            app.launchArguments =
                base + [
                    "--ui-test-profile-evidence", "--ui-test-pick-photo",
                    "-AppleLanguages", "(\(language))", "-AppleLocale", locale,
                ]
            app.launch()
            openProfile(app)
            let month = app.textFields["profile-birth-month"]
            revealEditable(month, in: app)
            month.tap()
            month.typeText("5\n")
            waitForProfileKeyboardDismissal(app)
            let monthLabel = app.staticTexts["profile-birth-month-label"]
            reveal(monthLabel, in: app, fullyVisible: true, readOnly: true)
            XCTAssertTrue(monthLabel.exists)
            XCTAssertEqual(month.value as? String, "5")
            guard saveDraftBeforePublication(app) else { return }
            let save = reveal(app.buttons["profile-save"], in: app, fullyVisible: true)
            guard ready(save, stableFrame: true) else { return }
            let editorTextSize = save.value as? String ?? "unknown"
            attachProfileState(
                app, name: "profile-editor-\(language)", control: save, sizeSource: save)
            if #available(iOS 17.0, *) {
                guard compareEditorDynamicType(app, save: save, language: language) else { return }
            }
            restoreEditorAfterAudit(app)
            let editor = reveal(
                app.buttons["profile-photo-add"], in: app, above: true, fullyVisible: true,
                readOnly: true)
            guard ready(editor, stableFrame: true) else { return }
            auditAccessibility(app, state: "profile-editor-\(language)")
            restoreEditorAfterAudit(app)

            guard capturePreview(app, language: language) else { return }
            publish(app)
            captureSignedReadback(app, language: language, textSize: editorTextSize)
            captureProfilePhotos(app, language: language)
            captureWithdrawalRefusal(app, language: language)
        }

        @available(iOS 17.0, *)
        private func compareEditorDynamicType(
            _ app: XCUIApplication, save: XCUIElement, language: String
        ) -> Bool {
            captureAccessibilityProbe(
                app, type: .dynamicType, state: "profile-editor-save-\(language)")
            restoreEditorAfterAudit(app)
            let addPhoto = app.buttons["profile-photo-add"]
            let photo = reveal(
                addPhoto, in: app, above: true, fullyVisible: true, readOnly: true)
            guard ready(photo, stableFrame: true) else { return false }
            captureAccessibilityProbe(
                app, type: .dynamicType, state: "profile-editor-photo-\(language)")
            let restored = reveal(save, in: app, fullyVisible: true, readOnly: true)
            return ready(restored, stableFrame: true)
        }

        private func restoreEditorAfterAudit(_ app: XCUIApplication) {
            let addPhoto = app.buttons["profile-photo-add"]
            guard !addPhoto.exists, let screen = try? app.snapshot() else { return }
            let viewport = revealViewport(screen)
            let form = app.collectionViews.firstMatch
            if form.exists && revealAnchors(screen, visible: viewport).isEmpty {
                form.swipeDown()
            }
        }

        private func capturePreview(_ app: XCUIApplication, language: String) -> Bool {
            let preview = app.buttons["profile-preview"]
            reveal(preview, in: app, above: true, fullyVisible: true, readOnly: true)
            guard tapVisibleControl(preview, in: app) else { return false }
            let title =
                language == "ru"
                ? "\u{41f}\u{440}\u{435}\u{434}\u{43f}\u{440}\u{43e}\u{441}\u{43c}\u{43e}\u{442}\u{440} \u{43f}\u{440}\u{43e}\u{444}\u{438}\u{43b}\u{44f}"
                : "Profile preview"
            let destination = app.navigationBars[title]
            guard destination.waitForExistence(timeout: 15) else {
                failControl(destination, in: app, "Profile preview did not open")
                return false
            }
            let disclosure = app.staticTexts["profile-preview-disclosure"]
            reveal(disclosure, in: app, fullyVisible: true, readOnly: true)
            attachProfileState(
                app, name: "profile-preview-\(language)", control: disclosure,
                sizeSource: disclosure)
            auditAccessibility(app, state: "profile-preview-\(language)")
            let back = app.navigationBars.buttons.firstMatch
            guard ready(back) else { return false }
            back.tap()
            waitGone(disclosure, in: app)
            return true
        }

        private func captureWithdrawalRefusal(_ app: XCUIApplication, language: String) {
            app.terminate()
            app.launchArguments += ["--device-passcode", "--ui-test-fail-withdraw"]
            app.launch()
            let peer = app.staticTexts["peer-id"]
            XCTAssertTrue(peer.waitForExistence(timeout: 30), app.debugDescription)
            let expectedPeer = peer.label
            let settings = app.buttons["settings-open"]
            guard ready(settings) else { return }
            settings.tap()
            openAccountIdentities(in: app)
            let remove = reveal(app.buttons["settings-remove"], in: app, fullyVisible: true)
            guard ready(remove) else { return }
            remove.tap()
            let confirmTitle =
                language == "ru"
                ? "\u{423}\u{434}\u{430}\u{43b}\u{438}\u{442}\u{44c} \u{43d}\u{430}\u{432}\u{441}\u{435}\u{433}\u{434}\u{430}"
                : "Remove permanently"
            let confirm = app.alerts.buttons[confirmTitle]
            guard ready(confirm) else { return }
            confirm.tap()
            let warning = app.staticTexts["settings-remove-offline"]
            XCTAssertTrue(warning.waitForExistence(timeout: 30), app.debugDescription)
            XCTAssertTrue(warning.label.contains(expectedPeer))
            let retry = app.buttons["settings-remove-retry"]
            reveal(retry, in: app, fullyVisible: true)
            guard ready(retry) else { return }
            attachProfileState(
                app, name: "profile-withdrawal-refused-\(language)", control: retry,
                sizeSource: retry)
        }

        private func captureSignedReadback(
            _ app: XCUIApplication, language: String, textSize: String
        ) {
            let russianVerified =
                "\u{41e}\u{43f}\u{443}\u{431}\u{43b}\u{438}\u{43a}\u{43e}\u{432}\u{430}\u{43d}\u{43d}\u{44b}\u{439} "
                + "\u{43f}\u{440}\u{43e}\u{444}\u{438}\u{43b}\u{44c} "
                + "\u{43f}\u{440}\u{43e}\u{432}\u{435}\u{440}\u{435}\u{43d}"
            let verified = language == "en" ? "Published profile verified" : russianVerified
            // SwiftUI can expose this text under the readback container's identifier.
            let signed = app.descendants(matching: .any)
                .matching(identifier: "profile-published-readback")
                .matching(NSPredicate(format: "label CONTAINS %@", verified)).firstMatch
            reveal(signed, in: app, timeout: 180, fullyVisible: true, readOnly: true)
            guard signed.exists else { return }
            XCTAssertFalse(app.descendants(matching: .any)["profile-proof-progress"].exists)
            attachProfileState(
                app, name: "profile-published-\(language)", control: signed, textSize: textSize)
        }

        private func captureProfilePhotos(_ app: XCUIApplication, language: String) {
            let add = reveal(app.buttons["profile-photo-add"], in: app, above: true)
            guard ready(add) else { return }
            add.tap()
            let photo = app.descendants(matching: .any)["profile-photo-0"]
            reveal(photo, in: app, above: true, fullyVisible: true, readOnly: true)
            attachProfileState(
                app, name: "profile-photos-\(language)", control: photo, sizeSource: photo)
        }

        func attachSearchHideState(
            _ app: XCUIApplication, name: String, control: XCUIElement
        ) {
            attachProfileState(
                app, name: name, control: control,
                sizeSource: app.staticTexts["search-recovery-status"]
            )
        }

        private func attachProfileState(
            _ app: XCUIApplication, name: String, control: XCUIElement, sizeSource: XCUIElement
        ) {
            let size = sizeSource.value as? String ?? "unknown"
            attachProfileState(app, name: name, control: control, textSize: size)
        }

        private func attachProfileState(
            _ app: XCUIApplication, name: String, control: XCUIElement, textSize size: String
        ) {
            let frame = control.frame
            let viewport = revealViewport(try? app.snapshot())
            XCTAssertTrue(!frame.isEmpty && viewport.contains(frame))
            XCTAssertEqual(size, "accessibility-medium")
            let locale = app.launchArguments.contains("(ru)") ? "ru_RU" : "en_US"
            let geometry = XCTAttachment(
                string:
                    "element=\(frame) viewport=\(viewport) locale=\(locale) actualTextSize=\(size)"
            )
            geometry.name = "\(name)-geometry"
            geometry.lifetime = .keepAlways
            add(geometry)
            let screenshot = XCTAttachment(screenshot: app.screenshot())
            screenshot.name = name
            screenshot.lifetime = .keepAlways
            add(screenshot)
        }
    }
#endif
