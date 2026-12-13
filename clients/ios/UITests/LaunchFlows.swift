import XCTest

// Every launch starts with the app lock skipped, so the start screen renders.
@MainActor
func unlockedApp() -> XCUIApplication {
    let app = XCUIApplication()
    app.launchArguments = ["--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)"]
    return app
}

@MainActor
func createIdentityFromLaunchScreen(_ app: XCUIApplication) {
    let create = app.buttons["identity-create"]
    guard ready(create) else { return }
    create.tap()
}

@MainActor
func shownPeerId(_ app: XCUIApplication) -> String {
    let peerId = app.staticTexts["peer-id"]
    XCTAssertTrue(peerId.waitForExistence(timeout: 10))
    return peerId.label
}

extension LaunchTests {
    func testSettingsCreatesAndSwitchesWithoutReplacingKeys() {
        let app = unlockedApp()
        app.launch()
        createIdentityFromLaunchScreen(app)
        let first = shownPeerId(app)
        app.buttons["settings-open"].tap()
        openAccountIdentities(in: app)
        createAnotherIdentity(app)
        let peer = app.staticTexts["peer-id"]
        XCTAssertEqual(
            XCTWaiter.wait(
                for: [
                    XCTNSPredicateExpectation(
                        predicate: NSPredicate(format: "label != %@", first), object: peer
                    )
                ], timeout: 10), .completed)
        XCTAssertNotEqual(shownPeerId(app), first)
        XCTAssertTrue(app.buttons["network-save"].waitForExistence(timeout: 10))
        app.buttons["settings-open"].tap()
        openSettingsCategory("settings-account", in: app)
        assertSettingsCollectionCount("settings-identities", count: 2, in: app)
        openSettingsCategory("settings-identities", in: app)
        let select = app.buttons.matching(
            NSPredicate(
                format: "identifier BEGINSWITH %@", "settings-select-"
            )
        ).firstMatch
        reveal(select, in: app, fullyVisible: true)
        guard ready(select) else { return }
        select.tap()
        XCTAssertEqual(
            XCTWaiter.wait(
                for: [
                    XCTNSPredicateExpectation(
                        predicate: NSPredicate(format: "label == %@", first), object: peer
                    )
                ], timeout: 30), .completed, app.debugDescription)
        app.terminate()
        app.launch()
        XCTAssertEqual(shownPeerId(app), first)
        app.terminate()
    }

    func testLanguageOpensSystemSettings() {
        let app = XCUIApplication()
        let persistentArguments = ["--device-passcode", "--ui-test-slot-root=\(UUID().uuidString)"]
        app.launchArguments = persistentArguments + ["--app-lock-new"]
        app.launch()
        defer { app.terminate() }
        let pin = "123456"
        enterAppLockPIN(app, "lock-pin", pin)
        enterAppLockPIN(app, "lock-pin-repeat", pin)
        let setLock = reveal(app.buttons["lock-set"], in: app)
        guard ready(setLock) else { return }
        setLock.tap()
        createIdentityFromLaunchScreen(app)
        let settings = app.buttons["settings-open"]
        guard ready(settings) else { return }
        settings.tap()
        openSettingsCategory("settings-appearance", in: app)
        let language = reveal(app.buttons["settings-language"], in: app, fullyVisible: true)
        guard ready(language) else { return }
        language.tap()

        let systemSettings = XCUIApplication(bundleIdentifier: "com.apple.Preferences")
        XCTAssertTrue(systemSettings.wait(for: .runningForeground, timeout: 15))
        restoreEnglishAfterLanguageTest(launchArguments: persistentArguments, pin: pin)
        selectSystemLanguage(
            "\u{0420}\u{0443}\u{0441}\u{0441}\u{043A}\u{0438}\u{0439}", in: systemSettings)

        // The system can terminate the app on a language change. Never activate it with
        // the enrollment arguments, which would clear the saved PIN on a relaunch.
        app.terminate()
        app.launchArguments = persistentArguments
        app.launch()
        let russianTitle =
            "\u{0412}\u{043D}\u{0435}\u{0448}\u{043D}\u{0438}\u{0439} \u{0432}\u{0438}\u{0434}"
        verifyLanguageAfterRelaunch(
            app, pin: pin, lockLabel: russianAppLocked, appearanceTitle: russianTitle)
    }

    func testAppearancePersistsAcrossRelaunchInEnglish() {
        checkAppearance(language: "en", dark: "Dark", light: "Light", system: "Follow the system")
    }

    func testAppearancePersistsAcrossRelaunchInRussian() {
        let dark = "\u{422}\u{451}\u{43c}\u{43d}\u{430}\u{44f}"
        let system =
            "\u{41a}\u{430}\u{43a} "
            + "\u{432} \u{441}\u{438}\u{441}\u{442}\u{435}\u{43c}\u{435}"
        let light = "\u{421}\u{432}\u{435}\u{442}\u{43b}\u{430}\u{44f}"
        checkAppearance(language: "ru", dark: dark, light: light, system: system)
    }

    private func checkAppearance(language: String, dark: String, light: String, system: String) {
        let app = unlockedApp()
        app.launchArguments += ["-AppleLanguages", "(\(language))", "--ui-test-appearance"]
        app.launch()
        createIdentityFromLaunchScreen(app)
        app.buttons["settings-open"].tap()
        openSettingsCategory("settings-appearance", in: app)
        let chooseDark = app.buttons[dark]
        XCTAssertTrue(chooseDark.waitForExistence(timeout: 10))
        chooseDark.tap()
        assertAppearance("dark", in: app)
        assertEffectiveAppearance("dark", in: app)

        app.terminate()
        app.launch()
        XCTAssertTrue(app.buttons["settings-open"].waitForExistence(timeout: 10))
        app.buttons["settings-open"].tap()
        openSettingsCategory("settings-appearance", in: app)
        assertAppearance("dark", in: app)
        assertEffectiveAppearance("dark", in: app)
        let chooseLight = app.buttons[light]
        guard ready(chooseLight) else { return }
        chooseLight.tap()
        assertAppearance("light", in: app)
        assertEffectiveAppearance("light", in: app)

        app.terminate()
        app.launch()
        let settings = app.buttons["settings-open"]
        guard ready(settings) else { return }
        settings.tap()
        openSettingsCategory("settings-appearance", in: app)
        assertAppearance("light", in: app)
        assertEffectiveAppearance("light", in: app)
        let followSystem = app.buttons[system]
        XCTAssertTrue(followSystem.waitForExistence(timeout: 10))
        followSystem.tap()
        assertAppearance("system", in: app)
    }

    private func assertEffectiveAppearance(_ value: String, in app: XCUIApplication) {
        let marker = app.staticTexts["effective-appearance"]
        let changed = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "label == %@", value), object: marker)
        XCTAssertEqual(XCTWaiter.wait(for: [changed], timeout: 10), .completed)
    }

    private func assertAppearance(_ value: String, in app: XCUIApplication) {
        let selection = app.staticTexts["saved-appearance"]
        let changed = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "label == %@", value), object: selection)
        XCTAssertEqual(
            XCTWaiter.wait(for: [changed], timeout: 10), .completed, app.debugDescription)
    }

    func testNetworkDraftSurvivesRelaunch() {
        let app = unlockedApp()
        app.launch()
        createIdentityFromLaunchScreen(app)
        openNetwork(app)
        let rows = app.textViews["network-bootstrap"]
        let name = app.textFields["network-name"]
        let save = app.buttons["network-save"]
        XCTAssertEqual(
            XCTWaiter.wait(
                for: [
                    XCTNSPredicateExpectation(
                        predicate: NSPredicate(format: "enabled == true"), object: save
                    )
                ], timeout: 10), .completed)
        rows.tap()
        typeSlowly("one.example:33445\ntwo.example:7070", into: rows)
        reveal(name, in: app).tap()
        name.typeText("friends")
        reveal(save, in: app).tap()
        let status = reveal(app.staticTexts["network-draft-status"], in: app)
        XCTAssertEqual(
            XCTWaiter.wait(
                for: [
                    XCTNSPredicateExpectation(
                        predicate: NSPredicate(format: "label CONTAINS %@", "Draft saved"),
                        object: status
                    )
                ], timeout: 10), .completed)
        XCTAssertTrue(status.label.contains("Draft saved"), status.label)

        app.terminate()
        app.launch()
        openNetwork(app)
        XCTAssertFalse(app.staticTexts["app-ready"].exists)
        XCTAssertEqual(
            XCTWaiter.wait(
                for: [
                    XCTNSPredicateExpectation(
                        predicate: NSPredicate(format: "enabled == true"),
                        object: app.buttons["network-save"]
                    )
                ], timeout: 10), .completed)
        XCTAssertEqual(
            app.textViews["network-bootstrap"].value as? String,
            "one.example:33445\ntwo.example:7070")
        XCTAssertEqual(reveal(app.textFields["network-name"], in: app).value as? String, "friends")
        app.terminate()
    }

    func testDamagedNetworkDraftShowsReadError() {
        let app = unlockedApp()
        app.launchArguments += ["--ui-test-corrupt-network-draft"]
        app.launch()
        createIdentityFromLaunchScreen(app)
        openNetwork(app)
        let status = reveal(app.staticTexts["network-draft-status"], in: app)
        XCTAssertEqual(
            XCTWaiter.wait(
                for: [
                    XCTNSPredicateExpectation(
                        predicate: NSPredicate(format: "label CONTAINS %@", "could not be read"),
                        object: status
                    )
                ], timeout: 10), .completed)
        XCTAssertTrue(status.label.contains("could not be read"), status.label)
        XCTAssertFalse(app.buttons["network-save"].isEnabled)
        app.terminate()
    }

    func testNetworkCheckShowsInvalidRow() {
        let app = unlockedApp()
        app.launch()
        createIdentityFromLaunchScreen(app)
        openNetwork(app)
        let save = app.buttons["network-save"]
        XCTAssertEqual(
            XCTWaiter.wait(
                for: [
                    XCTNSPredicateExpectation(
                        predicate: NSPredicate(format: "enabled == true"), object: save
                    )
                ], timeout: 10), .completed)
        guard enterBootstrapRows("not-an-address", in: app) else { return }
        let check = reveal(app.buttons["network-check"], in: app, fullyVisible: true)
        guard ready(check) else { return }
        check.tap()
        guard waitForFailedNetworkCheck(in: app) else { return }
        let result = app.descendants(matching: .any)["network-row-0"]
        reveal(result, in: app, fullyVisible: true, readOnly: true)
        XCTAssertTrue(
            result.exists && result.label.contains("Invalid address"), result.debugDescription)
        let next = reveal(
            app.buttons["network-continue"], in: app, fullyVisible: true, readOnly: true)
        XCTAssertTrue(next.exists && !next.isEnabled, next.debugDescription)
        let retry = reveal(check, in: app, above: true, fullyVisible: true)
        guard ready(retry) else { return }
        XCTAssertEqual(retry.label, "Retry connection")
        retry.tap()
        guard waitForFailedNetworkCheck(in: app) else { return }
        reveal(result, in: app, fullyVisible: true, readOnly: true)
        XCTAssertTrue(
            result.exists && result.label.contains("Invalid address"), result.debugDescription)
        app.terminate()
    }

    func testLocalNodeConnectsOnlyAfterContinue() {
        let app = unlockedApp()
        app.launch()
        createIdentityFromLaunchScreen(app)
        let peerID = shownPeerId(app)
        openNetwork(app)
        let save = app.buttons["network-save"]
        XCTAssertEqual(
            XCTWaiter.wait(
                for: [
                    XCTNSPredicateExpectation(
                        predicate: NSPredicate(format: "enabled == true"), object: save
                    )
                ], timeout: 10), .completed)
        let rows = app.textViews["network-bootstrap"]
        rows.tap()
        typeSlowly("127.0.0.1:33445", into: rows)
        let next = reveal(app.buttons["network-continue"], in: app)
        XCTAssertFalse(next.isEnabled)
        reveal(app.buttons["network-check"], in: app).tap()
        let status = reveal(app.staticTexts["network-check-status"], in: app)
        XCTAssertEqual(
            XCTWaiter.wait(
                for: [
                    XCTNSPredicateExpectation(
                        predicate: NSPredicate(
                            format: "label CONTAINS %@", "compatible node answered"),
                        object: status
                    )
                ], timeout: 30), .completed)
        XCTAssertTrue(reveal(next, in: app).isEnabled)
        next.tap()
        XCTAssertTrue(
            app.descendants(matching: .any)["profile-field-gender"].waitForExistence(timeout: 10))
        app.terminate()
        app.launch()
        XCTAssertEqual(shownPeerId(app), peerID)
        XCTAssertTrue(app.staticTexts["app-ready"].waitForExistence(timeout: 10))
        XCTAssertTrue(app.buttons["network-edit"].exists)
        XCTAssertFalse(app.buttons["network-save"].exists)
        app.terminate()
    }

    func testNetworkFailureRowsKeepTheirOrder() {
        let app = unlockedApp()
        app.launch()
        createIdentityFromLaunchScreen(app)
        openNetwork(app)
        let save = app.buttons["network-save"]
        XCTAssertEqual(
            XCTWaiter.wait(
                for: [
                    XCTNSPredicateExpectation(
                        predicate: NSPredicate(format: "enabled == true"), object: save
                    )
                ], timeout: 10), .completed)
        let addresses = "not-an-address\n127.0.0.1:33446\n127.0.0.1:33446\n127.0.0.1:33445/bad"
        guard enterBootstrapRows(addresses, in: app) else { return }
        let check = reveal(app.buttons["network-check"], in: app, fullyVisible: true)
        guard ready(check) else { return }
        check.tap()
        guard waitForFailedNetworkCheck(in: app) else { return }
        let expected = ["Invalid address", "Unreachable", "Duplicate address", "Invalid peer ID"]
        for (index, word) in expected.enumerated() {
            let result = app.descendants(matching: .any)["network-row-\(index)"]
            reveal(result, in: app, timeout: 15, fullyVisible: true, readOnly: true)
            XCTAssertTrue(result.exists && result.label.contains(word), result.debugDescription)
        }
        XCTAssertFalse(reveal(app.buttons["network-continue"], in: app).isEnabled)
        app.terminate()
    }

    func testWrongNetworkDisablesContinue() {
        let app = unlockedApp()
        app.launch()
        createIdentityFromLaunchScreen(app)
        openNetwork(app)
        let save = app.buttons["network-save"]
        XCTAssertEqual(
            XCTWaiter.wait(
                for: [
                    XCTNSPredicateExpectation(
                        predicate: NSPredicate(format: "enabled == true"), object: save
                    )
                ], timeout: 10), .completed)
        guard enterBootstrapRows("127.0.0.1:33445", in: app) else { return }
        let name = revealEditable(app.textFields["network-name"], in: app)
        guard ready(name) else { return }
        name.tap()
        name.typeText("city")
        let entered = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "value == %@", "city"), object: name)
        guard XCTWaiter.wait(for: [entered], timeout: 15) == .completed else {
            return XCTFail("The network editor did not contain the wrong-network name")
        }
        let check = reveal(app.buttons["network-check"], in: app, fullyVisible: true)
        guard ready(check) else { return }
        check.tap()
        guard waitForFailedNetworkCheck(in: app) else { return }
        let result = app.descendants(matching: .any)["network-row-0"]
        reveal(result, in: app, fullyVisible: true, readOnly: true)
        guard result.exists else { return XCTFail("Wrong-network result did not appear") }
        XCTAssertTrue(result.label.contains("Wrong network"), result.label)
        XCTAssertFalse(reveal(app.buttons["network-continue"], in: app).isEnabled)
        app.terminate()
    }

    func testCancelRetryAndRestartKeepDraft() {
        let app = unlockedApp()
        app.launch()
        createIdentityFromLaunchScreen(app)
        openNetwork(app)
        let save = app.buttons["network-save"]
        XCTAssertEqual(
            XCTWaiter.wait(
                for: [
                    XCTNSPredicateExpectation(
                        predicate: NSPredicate(format: "enabled == true"), object: save
                    )
                ], timeout: 10), .completed)
        let rows = app.textViews["network-bootstrap"]
        rows.tap()
        typeSlowly("127.0.0.1:33447", into: rows)
        reveal(app.buttons["network-check"], in: app).tap()
        let cancel = reveal(app.buttons["network-cancel"], in: app)
        XCTAssertTrue(cancel.exists)
        cancel.tap()
        let status = reveal(app.staticTexts["network-check-status"], in: app)
        XCTAssertEqual(
            XCTWaiter.wait(
                for: [
                    XCTNSPredicateExpectation(
                        predicate: NSPredicate(format: "label CONTAINS %@", "Check cancelled"),
                        object: status
                    )
                ], timeout: 15), .completed)
        let retry = app.buttons["network-check"]
        XCTAssertEqual(retry.label, "Retry connection")
        retry.tap()
        let result = app.descendants(matching: .any)["network-row-0"]
        XCTAssertTrue(reveal(result, in: app, timeout: 15).exists)
        XCTAssertTrue(result.label.contains("Unreachable"), result.label)
        XCTAssertFalse(reveal(app.buttons["network-continue"], in: app).isEnabled)

        app.terminate()
        app.launch()
        openNetwork(app)
        XCTAssertEqual(
            XCTWaiter.wait(
                for: [
                    XCTNSPredicateExpectation(
                        predicate: NSPredicate(format: "enabled == true"),
                        object: app.buttons["network-save"]
                    )
                ], timeout: 10), .completed)
        XCTAssertEqual(app.textViews["network-bootstrap"].value as? String, "127.0.0.1:33447")
        app.terminate()
    }

    /// The button stays disabled until the identity list loads, and `tap()` does not wait for that.
    func createAnotherIdentity(_ app: XCUIApplication) {
        let create = reveal(app.buttons["settings-create"], in: app)
        XCTAssertEqual(
            XCTWaiter.wait(
                for: [
                    XCTNSPredicateExpectation(
                        predicate: NSPredicate(format: "isEnabled == true"), object: create
                    )
                ], timeout: 10), .completed, app.debugDescription)
        create.tap()
    }

    func openNetwork(_ app: XCUIApplication) {
        if app.buttons["network-save"].waitForExistence(timeout: 10) { return }
        let link = app.buttons["network-edit"]
        XCTAssertTrue(link.waitForExistence(timeout: 10), app.debugDescription)
        link.tap()
        XCTAssertTrue(app.buttons["network-save"].waitForExistence(timeout: 10))
    }

    /// Practice D1: Xcode's double-length pseudo-language; every string comes from the catalog.
    func testDoubleLengthPseudoLanguage() {
        let app = unlockedApp()
        app.launchArguments += ["-NSDoubleLocalizedStrings", "YES"]
        app.launch()
        createIdentityFromLaunchScreen(app)
        // Doubled header rows push the lazy form's save button below the screen.
        let save = reveal(app.buttons["network-save"], in: app)
        XCTAssertTrue(save.exists)
        let text = save.label
        XCTAssertTrue(text.hasPrefix("Save draft") && text.count >= 2 * "Save draft".count, text)
        XCTAssertTrue(save.isHittable)
        app.terminate()
    }

    func testRussianLanguage() {
        let app = unlockedApp()
        app.launchArguments += ["-AppleLanguages", "(ru)", "-AppleLocale", "ru_RU"]
        app.launch()
        createIdentityFromLaunchScreen(app)
        let save = app.buttons["network-save"]
        XCTAssertTrue(save.waitForExistence(timeout: 10))
        XCTAssertEqual(
            save.label,
            "\u{0421}\u{043e}\u{0445}\u{0440}\u{0430}\u{043d}\u{0438}\u{0442}\u{044c} "
                + "\u{0447}\u{0435}\u{0440}\u{043d}\u{043e}\u{0432}\u{0438}\u{043a}")
        app.terminate()
    }

    func testHiddenReadyDoesNotSatisfyLaunchContract() {
        let app = unlockedApp()
        app.launchArguments += ["--break-ui"]
        app.launch()
        createIdentityFromLaunchScreen(app)
        XCTAssertTrue(app.staticTexts["DYApp"].waitForExistence(timeout: 10))
        XCTAssertFalse(app.staticTexts["app-ready"].exists)
        app.terminate()
    }
}
