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
            createIdentity(app)
            let acknowledge = app.buttons["identity-persistence-ack"]
            guard ready(acknowledge) else { return }
            let renderedTextSize = acknowledge.value as? String
            XCTAssertEqual(renderedTextSize, "accessibility-medium")
            let peer = shownPeerId(app)
            let frame = acknowledge.frame
            XCTAssertTrue(!frame.isEmpty && app.frame.contains(frame))
            let stem = "identity-persistence-\(language)"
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
            acknowledge.tap()
            let dismissed = XCTNSPredicateExpectation(
                predicate: NSPredicate(format: "exists == false"), object: acknowledge)
            XCTAssertEqual(XCTWaiter.wait(for: [dismissed], timeout: 15), .completed)
            XCTAssertEqual(shownPeerId(app), peer)
        }
    }
#endif
