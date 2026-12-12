#if DEBUG && IOS_UI_FIXTURES
    import XCTest

    @MainActor
    final class PersistenceNoticeUITests: XCTestCase {
        override func setUp() {
            super.setUp()
            continueAfterFailure = false
        }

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
            createIdentityFromLaunchScreen(app)
            let acknowledge = app.buttons["identity-persistence-ack"]
            guard ready(acknowledge) else { return }
            let message = app.staticTexts["identity-persistence-message"]
            XCTAssertTrue(message.waitForExistence(timeout: 10))
            XCTAssertFalse(
                app.staticTexts["Fixture: selection durability could not be confirmed"].exists)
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
            guard captureIdentitySettings(app, language: language, locale: locale) else { return }
            captureInvalidAddress(app, language: language, locale: locale)
            app.terminate()
            captureMissingKeyRecovery(language: language, locale: locale, textSize: textSize)
        }

        private func captureMissingKeyRecovery(language: String, locale: String, textSize: String) {
            let app = XCUIApplication()
            app.launchArguments = [
                "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
                "--ui-test-identity-fixture=missing-slot-key", "-AppleLanguages", "(\(language))",
                "-AppleLocale", locale, "-UIPreferredContentSizeCategoryName", textSize,
            ]
            app.launch()
            let recovery = app.staticTexts["identity-recovery"]
            XCTAssertTrue(recovery.waitForExistence(timeout: 10), app.debugDescription)
            XCTAssertTrue(app.frame.contains(recovery.frame) && !recovery.frame.isEmpty)
            XCTAssertFalse(app.buttons["identity-create"].exists)
            let retry = app.buttons["identity-retry"]
            guard ready(retry) else { return }
            let retryTitle =
                language == "ru"
                ? "\u{41f}\u{43e}\u{432}\u{442}\u{43e}\u{440}\u{438}\u{442}\u{44c}" : "Retry"
            XCTAssertEqual(retry.label, retryTitle)
            capture("identity-recovery-\(language)", control: retry, app: app, locale: locale)
        }

        private func captureIdentitySettings(
            _ app: XCUIApplication, language: String, locale: String
        ) -> Bool {
            let settings = reveal(app.buttons["settings-open"], in: app, above: true)
            guard ready(settings) else { return false }
            settings.tap()
            let account = reveal(app.buttons["settings-account"], in: app, fullyVisible: true)
            guard ready(account) else { return false }
            let accountTitle =
                language == "ru" ? "\u{410}\u{43a}\u{43a}\u{430}\u{443}\u{43d}\u{442}" : "Account"
            XCTAssertEqual(account.label, accountTitle)
            capture("settings-hub-\(language)", control: account, app: app, locale: locale)
            account.tap()

            let back = app.buttons["settings-category-back"]
            guard ready(back) else { return false }
            assertSettingsCollectionCount("settings-identities", count: 1, in: app)
            capture("settings-account-\(language)", control: back, app: app, locale: locale)
            openSettingsCategory("settings-identities", in: app)
            let active = app.descendants(matching: .any)["settings-active"].firstMatch
            guard active.waitForExistence(timeout: 10) else {
                XCTFail("The local identity did not appear: \(app.debugDescription)")
                return false
            }
            reveal(active, in: app, fullyVisible: true, readOnly: true)
            let inventoryBack = app.buttons["settings-identities-back"]
            guard ready(inventoryBack) else { return false }
            let russianClose = "\u{417}\u{430}\u{43a}\u{440}\u{44b}\u{442}\u{44c}"
            XCTAssertEqual(inventoryBack.label, language == "ru" ? russianClose : "Close")
            capture(
                "settings-identities-\(language)", control: inventoryBack, app: app, locale: locale)
            captureRemovalConfirmation(
                app, language: language, locale: locale, sizeControl: inventoryBack)
            guard ready(inventoryBack) else { return false }
            inventoryBack.tap()
            waitGone(inventoryBack, in: app)
            guard ready(back) else { return false }
            back.tap()
            waitGone(back, in: app)
            guard captureAppearanceSettings(app, language: language, locale: locale) else {
                return false
            }
            guard captureAboutSettings(app, language: language, locale: locale) else {
                return false
            }
            let rootBack = app.navigationBars.buttons.firstMatch
            guard ready(rootBack) else { return false }
            rootBack.tap()
            return true
        }

        private func captureRemovalConfirmation(
            _ app: XCUIApplication, language: String, locale: String, sizeControl: XCUIElement
        ) {
            let size = sizeControl.value as? String
            let remove = reveal(app.buttons["settings-remove"], in: app, fullyVisible: true)
            guard ready(remove) else { return }
            remove.tap()
            let alert = app.alerts.firstMatch
            guard alert.waitForExistence(timeout: 10) else {
                return XCTFail("Identity removal confirmation did not appear")
            }
            let cancel = alert.buttons[
                language == "ru"
                    ? "\u{41E}\u{441}\u{442}\u{430}\u{432}\u{438}\u{442}\u{44C} \u{438}\u{434}\u{435}\u{43D}\u{442}\u{438}\u{447}\u{43D}\u{43E}\u{441}\u{442}\u{44C}"
                    : "Keep identity"]
            guard ready(cancel, stableFrame: true) else { return }
            capture(
                "settings-identity-removal-\(language)", control: alert, app: app, locale: locale,
                observedSize: size)
            cancel.tap()
            waitGone(alert, in: app)
        }

        private func captureAppearanceSettings(
            _ app: XCUIApplication, language: String, locale: String
        ) -> Bool {
            openSettingsCategory("settings-appearance", in: app)
            let languageButton = reveal(
                app.buttons["settings-language"], in: app, fullyVisible: true)
            guard ready(languageButton) else { return false }
            XCTAssertEqual(
                languageButton.label, language == "ru" ? "\u{42f}\u{437}\u{44b}\u{43a}" : "Language"
            )
            let back = app.buttons["settings-category-back"]
            guard ready(back) else { return false }
            capture("settings-appearance-\(language)", control: back, app: app, locale: locale)
            back.tap()
            waitGone(back, in: app)
            return true
        }

        private func captureAboutSettings(
            _ app: XCUIApplication, language: String, locale: String
        ) -> Bool {
            openSettingsCategory("settings-about", in: app)
            let version = app.staticTexts["settings-version"]
            reveal(version, in: app, fullyVisible: true, readOnly: true)
            guard version.exists else {
                XCTFail("The About release version did not render")
                return false
            }
            let russianVersion = "\u{412}\u{435}\u{440}\u{441}\u{438}\u{44f}"
            XCTAssertEqual(
                version.label, language == "ru" ? "\(russianVersion) 0.0.1" : "Version 0.0.1")
            let back = app.buttons["settings-category-back"]
            guard ready(back) else { return false }
            capture(
                "settings-about-\(language)", control: version, app: app, locale: locale,
                textSizeControl: back)
            back.tap()
            waitGone(back, in: app)
            return true
        }

        private func captureInvalidAddress(
            _ app: XCUIApplication, language: String, locale: String
        ) {
            guard enterBootstrapRows("not-an-address", in: app, above: true) else { return }
            let check = reveal(app.buttons["network-check"], in: app, fullyVisible: true)
            guard ready(check) else { return }
            check.tap()
            guard waitForFailedNetworkCheck(in: app, language: language) else { return }
            let result = app.descendants(matching: .any)["network-row-0"]
            reveal(result, in: app, fullyVisible: true, readOnly: true)
            guard result.exists else {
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
            capture(
                "network-invalid-address-\(language)", control: result, app: app, locale: locale)
            let next = app.buttons["network-continue"]
            reveal(next, in: app)
            XCTAssertTrue(next.exists)
            XCTAssertFalse(next.isEnabled)
        }

        private func capture(
            _ stem: String, control: XCUIElement, app: XCUIApplication, locale: String,
            textSizeControl: XCUIElement? = nil, observedSize: String? = nil
        ) {
            let renderedTextSize = observedSize ?? (textSizeControl ?? control).value as? String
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
