#if DEBUG && IOS_UI_FIXTURES
    import XCTest

    extension LaunchTests {
        func testIdentityPersistenceNoticeInEnglish() {
            checkPersistenceNotice(language: "en", locale: "en_US")
        }

        func testIdentityPersistenceNoticeInRussian() {
            checkPersistenceNotice(language: "ru", locale: "ru_RU")
        }

        private func checkPersistenceNotice(language: String, locale: String) {
            let app = unlockedApp()
            let textSize = "UICTContentSizeCategoryAccessibilityM"
            app.launchArguments += [
                "--ui-test-persistence-notice", "-AppleLanguages", "(\(language))",
                "-AppleLocale", locale, "-UIPreferredContentSizeCategoryName", textSize,
            ]
            app.launch()
            let receive = app.buttons["identity-receive"]
            guard ready(receive) else { return }
            capture("identity-setup-\(language)", control: receive, app: app, locale: locale)
            createIdentity(app)
            let acknowledge = app.buttons["identity-persistence-ack"]
            guard ready(acknowledge) else { return }
            let peer = shownPeerId(app)
            capture(
                "identity-persistence-\(language)", control: acknowledge, app: app, locale: locale)
            acknowledge.tap()
            let dismissed = XCTNSPredicateExpectation(
                predicate: NSPredicate(format: "exists == false"), object: acknowledge)
            XCTAssertEqual(XCTWaiter.wait(for: [dismissed], timeout: 15), .completed)
            XCTAssertEqual(shownPeerId(app), peer)
            let save = reveal(app.buttons["network-save"], in: app)
            guard ready(save) else { return }
            let loaded = XCTNSPredicateExpectation(
                predicate: NSPredicate(format: "enabled == true"), object: save)
            XCTAssertEqual(XCTWaiter.wait(for: [loaded], timeout: 10), .completed)
            capture("network-setup-\(language)", control: save, app: app, locale: locale)
            captureInvalidAddress(app, language: language, locale: locale)
        }

        private func captureInvalidAddress(
            _ app: XCUIApplication, language: String, locale: String
        ) {
            let editor = app.textViews["network-bootstrap"]
            revealEditable(editor, in: app, above: true)
            guard ready(editor) else { return }
            editor.tap()
            typeSlowly("not-an-address", into: editor)
            let check = reveal(app.buttons["network-check"], in: app)
            guard ready(check) else { return }
            check.tap()
            let result = app.descendants(matching: .any)["network-row-0"]
            guard result.waitForExistence(timeout: 10) else {
                XCTFail("Invalid address result did not appear")
                return
            }
            let expected =
                language == "ru"
                ? "\u{41d}\u{435}\u{432}\u{435}" + "\u{440}\u{43d}\u{44b}\u{439}"
                    + " \u{430}\u{434}\u{440}\u{435}\u{441}"
                : "Invalid address"
            XCTAssertTrue(result.label.contains("not-an-address"), result.label)
            XCTAssertTrue(result.label.contains(expected), result.label)
            reveal(result, in: app, fullyVisible: true)
            capture(
                "network-invalid-address-\(language)", control: result, app: app, locale: locale)
            let next = app.buttons["network-continue"]
            reveal(next, in: app)
            XCTAssertTrue(next.exists)
            XCTAssertFalse(next.isEnabled)
        }

        private func capture(
            _ stem: String, control: XCUIElement, app: XCUIApplication, locale: String
        ) {
            let renderedTextSize = control.value as? String
            XCTAssertEqual(renderedTextSize, "accessibility-medium")
            let frame = control.frame
            XCTAssertTrue(!frame.isEmpty && app.frame.contains(frame))
            let image = XCTAttachment(screenshot: app.screenshot())
            image.name = stem
            image.lifetime = .keepAlways
            add(image)
            let geometry = XCTAttachment(
                string:
                    "element=\(frame) viewport=\(app.frame) locale=\(locale) "
                    + "actualTextSize=\(renderedTextSize ?? "unknown")")
            geometry.name = "\(stem)-geometry"
            geometry.lifetime = .keepAlways
            add(geometry)
        }
    }
#endif
