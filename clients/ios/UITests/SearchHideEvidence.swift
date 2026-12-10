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
            connectLocalNode(app)
            app.terminate()
            app.launchArguments =
                base + [
                    "--ui-test-profile-evidence", "--ui-test-pick-photo",
                    "-AppleLanguages", "(\(language))",
                    "-AppleLocale",
                    locale, "-UIPreferredContentSizeCategoryName",
                    "UICTContentSizeCategoryAccessibilityM",
                ]
            app.launch()
            openProfile(app)
            let month = app.textFields["profile-birth-month"]
            revealEditable(month, in: app)
            month.tap()
            month.typeText("5\n")
            waitForProfileKeyboardDismissal(app)
            guard saveDraftBeforePublication(app) else { return }
            let save = reveal(app.buttons["profile-save"], in: app, fullyVisible: true)
            guard ready(save, stableFrame: true) else { return }
            attachProfileState(
                app, name: "profile-editor-\(language)", control: save, sizeSource: save)

            let preview = reveal(app.buttons["profile-preview"], in: app, fullyVisible: true)
            guard ready(preview) else { return }
            preview.tap()
            let disclosure = app.staticTexts["profile-preview-disclosure"]
            reveal(disclosure, in: app, fullyVisible: true, readOnly: true)
            attachProfileState(
                app, name: "profile-preview-\(language)", control: disclosure,
                sizeSource: disclosure)
            let back = app.navigationBars.buttons.firstMatch
            guard ready(back) else { return }
            back.tap()
            waitGone(disclosure, in: app)

            publish(app)
            let signed = app.staticTexts["profile.published"]
            reveal(signed, in: app, timeout: 180, fullyVisible: true, readOnly: true)
            attachProfileState(
                app, name: "profile-published-\(language)", control: signed, sizeSource: signed)
            captureProfilePhotos(app, language: language)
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
            let frame = control.frame
            let viewport = revealViewport(try? app.snapshot())
            XCTAssertTrue(!frame.isEmpty && viewport.contains(frame))
            let size = sizeSource.value as? String ?? "unknown"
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
