import XCTest

// XCUIApplication is main-actor isolated.
@MainActor
final class LaunchTests: XCTestCase {
    override func setUp() {
        super.setUp()
        continueAfterFailure = false
    }

    func testLaunchRenderAndTerminate() {
        let app = unlockedApp()
        app.launch()
        XCTAssertTrue(app.buttons["identity-create"].waitForExistence(timeout: 10))
        XCTAssertFalse(app.staticTexts["peer-id"].exists)
        createIdentityFromLaunchScreen(app)
        XCTAssertTrue(app.staticTexts["DYApp"].waitForExistence(timeout: 10))
        XCTAssertTrue(app.buttons["network-save"].waitForExistence(timeout: 10))
        XCTAssertFalse(app.staticTexts["app-ready"].exists)
        // The peer ID comes from the Rust core through the UniFFI bindings.
        let peerId = app.staticTexts["peer-id"]
        XCTAssertTrue(peerId.waitForExistence(timeout: 10))
        XCTAssertNotNil(
            peerId.label.range(of: "^[0-9a-f]{64}$", options: .regularExpression),
            "Unexpected peer ID")
        app.terminate()
        XCTAssertTrue(app.wait(for: .notRunning, timeout: 10))
    }

    func testFirstRunReceiveOpensNetworkSetup() {
        let app = unlockedApp()
        app.launchArguments += ["-AppleLanguages", "(en)"]
        app.launch()
        let receive = app.buttons["identity-receive"]
        XCTAssertTrue(receive.waitForExistence(timeout: 10))
        receive.tap()
        XCTAssertTrue(app.buttons["network-save"].waitForExistence(timeout: 10))
        let peerID = shownPeerId(app)
        let start = app.buttons["link-receive-start"]
        XCTAssertFalse(start.exists)
        connectToLocalNode(app)
        verifyReceiveInvitation(start, in: app, peerID: peerID)
    }

    private func connectToLocalNode(_ app: XCUIApplication) {
        let seeds = reveal(app.textViews["network-bootstrap"], in: app, fullyVisible: true)
        seeds.tap()
        let seed = "127.0.0.1:33445"
        typeSlowly(seed, into: seeds)
        let entered = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "value == %@", seed), object: seeds)
        XCTAssertEqual(XCTWaiter.wait(for: [entered], timeout: 10), .completed)
        reveal(app.buttons["network-check"], in: app).tap()
        guard waitForCompatibleNode(app) else { return }
        let next = reveal(app.buttons["network-continue"], in: app)
        guard ready(next) else { return }
        next.tap()
    }

    private func waitForCompatibleNode(_ app: XCUIApplication) -> Bool {
        let status = app.staticTexts["network-check-status"]
        let answered = XCTNSPredicateExpectation(
            predicate: NSPredicate(
                format: "exists == true AND label BEGINSWITH %@", "A compatible node answered."),
            object: status)
        guard XCTWaiter.wait(for: [answered], timeout: 30) == .completed else {
            let detail = status.exists ? status.label : "status absent"
            XCTFail("Bootstrap check did not report a compatible node: \(detail)")
            return false
        }
        return true
    }

    private func verifyReceiveInvitation(
        _ start: XCUIElement, in app: XCUIApplication, peerID: String
    ) {
        XCTAssertTrue(start.waitForExistence(timeout: 10))
        let sourceReady = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "enabled == true"), object: start)
        XCTAssertEqual(XCTWaiter.wait(for: [sourceReady], timeout: 10), .completed)
        startReceive(start, in: app)
        let code = reveal(app.staticTexts["link-receive-code"], in: app)
        guard ready(code) else { return }
        let firstCode = code.label
        XCTAssertFalse(firstCode.isEmpty)
        reveal(app.buttons["link-receive-cancel"], in: app).tap()
        XCTAssertTrue(start.waitForExistence(timeout: 10))
        XCTAssertFalse(code.exists)
        startReceive(start, in: app)
        let replacement = reveal(code, in: app)
        guard ready(replacement) else { return }
        XCTAssertFalse(replacement.label.isEmpty)
        XCTAssertNotEqual(replacement.label, firstCode)
        reveal(app.buttons["link-receive-exit"], in: app).tap()
        XCTAssertTrue(app.staticTexts["app-ready"].waitForExistence(timeout: 10))
        XCTAssertEqual(shownPeerId(app), peerID)
        XCTAssertFalse(code.exists)
    }

    private func startReceive(_ start: XCUIElement, in app: XCUIApplication) {
        guard ready(reveal(start, in: app, fullyVisible: true)) else { return }
        start.tap()
        XCTAssertTrue(
            app.staticTexts["link-receive-waiting"].waitForExistence(timeout: 10),
            app.debugDescription)
    }

    /// The stored identity key survives a restart: the second launch unwraps the same peer ID.
    func testRelaunchKeepsPeerId() {
        let app = unlockedApp()
        app.launch()
        createIdentityFromLaunchScreen(app)
        let first = shownPeerId(app)
        XCTAssertNotNil(first.range(of: "^[0-9a-f]{64}$", options: .regularExpression), first)
        app.terminate()
        app.launch()
        XCTAssertEqual(shownPeerId(app), first)
        app.terminate()
    }

    func testLinkOwnerRejectsAlteredInvitationBeforeConfirmation() {
        let app = unlockedApp()
        app.launchArguments += ["-AppleLanguages", "(en)"]
        app.launch()
        createIdentityFromLaunchScreen(app)
        let peer = shownPeerId(app)
        XCTAssertTrue(app.buttons["network-save"].waitForExistence(timeout: 10))
        connectToLocalNode(app)
        XCTAssertTrue(
            app.descendants(matching: .any)["profile-field-gender"].waitForExistence(timeout: 10))
        app.terminate()
        app.launch()
        XCTAssertTrue(app.staticTexts["app-ready"].waitForExistence(timeout: 10))
        let settings = app.buttons["settings-open"]
        guard ready(settings) else { return }
        settings.tap()
        openSettingsCategory("settings-account", in: app)
        openSettingsCategory("settings-devices", in: app)
        let refresh = reveal(app.buttons["devices-refresh"], in: app)
        let readyToRefresh = NSPredicate(format: "exists == true AND enabled == true")
        XCTAssertEqual(
            XCTWaiter.wait(
                for: [XCTNSPredicateExpectation(predicate: readyToRefresh, object: refresh)],
                timeout: 15), .completed)
        refresh.tap()
        XCTAssertEqual(
            XCTWaiter.wait(
                for: [XCTNSPredicateExpectation(predicate: readyToRefresh, object: refresh)],
                timeout: 15), .completed)
        XCTAssertFalse(app.buttons["device-disconnect"].exists)
        app.buttons["settings-devices-back"].tap()
        let field = reveal(app.textFields["link-owner-code"], in: app, fullyVisible: true)
        guard ready(field) else { return }
        field.tap()
        typeSlowly("dyapp-link:1:invalid", into: field)
        let prepare = reveal(app.buttons["link-owner-prepare"], in: app)
        let enabled = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "enabled == true"), object: prepare)
        XCTAssertEqual(XCTWaiter.wait(for: [enabled], timeout: 10), .completed)
        guard prepare.isEnabled, ready(prepare) else { return }
        prepare.tap()
        let error = reveal(app.staticTexts["link-owner-code-error"], in: app)
        XCTAssertEqual(
            error.label, "This is not a link code. Copy the whole code from the new device.")
        XCTAssertFalse(app.buttons["link-owner-confirm"].exists)
        guard returnToSettingsHub(app) else { return }
        openAccountIdentities(in: app)
        let selected = reveal(
            app.descendants(matching: .any)["settings-active"], in: app, above: true)
        XCTAssertTrue(selected.label.contains(peer))
    }

    func testSettingsListsTheSelectedIdentity() {
        let app = unlockedApp()
        app.launch()
        createIdentityFromLaunchScreen(app)
        let peerID = shownPeerId(app)
        let settings = app.buttons["settings-open"]
        XCTAssertTrue(settings.waitForExistence(timeout: 10))
        settings.tap()
        openSettingsCategory("settings-account", in: app)
        XCTAssertTrue(app.buttons["settings-network"].exists)
        assertSettingsCollectionCount("settings-identities", count: 1, in: app)
        openSettingsCategory("settings-identities", in: app)
        let selected = app.descendants(matching: .any)["settings-active"]
        XCTAssertTrue(selected.waitForExistence(timeout: 10))
        XCTAssertTrue(selected.label.contains(peerID), selected.label)
        app.buttons["settings-identities-back"].tap()
        let back = app.buttons["settings-category-back"]
        guard ready(back) else { return }
        back.tap()
        openSettingsCategory("settings-about", in: app)
        let version = app.staticTexts["settings-version"]
        reveal(version, in: app)
        XCTAssertEqual(version.label, "Version 0.0.1")
        app.terminate()
    }
}

extension LaunchTests {
    func restoreEnglishAfterLanguageTest(launchArguments: [String], pin: String) {
        let restore: @Sendable () async throws -> Void = { @MainActor in
            let app = XCUIApplication()
            app.terminate()
            let settings = XCUIApplication(bundleIdentifier: "com.apple.Preferences")
            settings.activate()
            guard settings.wait(for: .runningForeground, timeout: 15) else {
                XCTFail("Could not reopen System Settings to restore English")
                return
            }
            self.selectSystemLanguage("English", in: settings)
            app.launchArguments = launchArguments
            app.launch()
            defer { app.terminate() }
            self.verifyLanguageAfterRelaunch(
                app, pin: pin, lockLabel: "App is locked", appearanceTitle: "Appearance")
        }
        addTeardownBlock(restore)
    }

    func verifyLanguageAfterRelaunch(
        _ app: XCUIApplication, pin: String, lockLabel: String, appearanceTitle: String
    ) {
        guard assertLanguageLock(app, label: lockLabel) else { return }
        enterAppLockPIN(app, "lock-pin", pin)
        let unlock = reveal(app.buttons["lock-unlock"], in: app)
        guard ready(unlock) else { return }
        unlock.tap()
        let settings = app.buttons["settings-open"]
        guard ready(settings, timeout: 30) else { return }
        settings.tap()
        openSettingsCategory("settings-appearance", in: app)
        XCTAssertTrue(
            app.navigationBars[appearanceTitle].waitForExistence(timeout: 15),
            app.debugDescription)
    }

    func selectSystemLanguage(_ choice: String, in settings: XCUIApplication) {
        let appRow = settings.buttons["com.dyapp.ios"].firstMatch
        let apps = settings.navigationBars["Apps"]
        let language = settings.descendants(matching: .any)["Language"].firstMatch
        let option = settings.descendants(matching: .any)[choice].firstMatch
        let routeNames = ["Apps", "Language", choice]
        let route = settings.descendants(matching: .any).matching(
            NSPredicate(format: "identifier IN %@ OR label IN %@", routeNames, routeNames)
        ).firstMatch
        guard route.waitForExistence(timeout: 30) else {
            XCTFail(
                "System Settings did not open an app language route: \(settings.debugDescription)")
            return
        }
        if apps.exists {
            if !appRow.exists || !appRow.isHittable {
                let search = apps.searchFields.firstMatch
                guard ready(search) else { return }
                search.tap()
                search.typeText("DYApp")
            }
            guard ready(appRow) else { return }
            appRow.tap()
        }
        if !option.exists {
            guard ready(language, timeout: 15) else { return }
            language.tap()
        }
        guard ready(option, timeout: 15) else { return }
        option.tap()
    }

    @objc
    func testSettingsRemoveCancelThenSelectSurvivorAfterConfirm() {
        let app = unlockedApp()
        app.launch()
        createIdentityFromLaunchScreen(app)
        let first = shownPeerId(app)
        app.buttons["settings-open"].tap()
        openSettingsCategory("settings-account", in: app)
        openSettingsCategory("settings-identities", in: app)
        createAnotherIdentity(app)
        let peer = app.staticTexts["peer-id"]
        XCTAssertEqual(
            XCTWaiter.wait(
                for: [
                    XCTNSPredicateExpectation(
                        predicate: NSPredicate(format: "label != %@", first), object: peer
                    )
                ], timeout: 10), .completed)
        let second = shownPeerId(app)
        app.buttons["settings-open"].tap()
        openSettingsCategory("settings-account", in: app)
        openSettingsCategory("settings-identities", in: app)
        let remove = reveal(app.buttons["settings-remove"], in: app)
        XCTAssertTrue(remove.waitForExistence(timeout: 10))
        remove.tap()
        let alert = app.alerts["Remove identity?"]
        XCTAssertTrue(alert.waitForExistence(timeout: 10))
        assertLastCopyWarning(in: alert, peerId: second)
        alert.buttons["Keep identity"].tap()
        waitGone(alert, in: app)
        guard ready(remove) else { return }
        remove.tap()
        let confirm = alert.buttons["Remove permanently"]
        guard ready(confirm) else { return }
        confirm.tap()
        XCTAssertTrue(app.staticTexts["identity-picker"].waitForExistence(timeout: 10))
        let select = app.buttons.matching(
            NSPredicate(
                format: "identifier BEGINSWITH %@", "identity-picker-select-"
            )
        ).firstMatch
        XCTAssertTrue(select.waitForExistence(timeout: 10))
        select.tap()
        XCTAssertEqual(shownPeerId(app), first)
        app.terminate()
        app.launch()
        XCTAssertEqual(shownPeerId(app), first)
        app.terminate()
    }
}

extension LaunchTests {
    private func assertLastCopyWarning(in alert: XCUIElement, peerId: String) {
        let warning = alert.staticTexts.matching(
            NSPredicate(
                format: "label CONTAINS %@ AND label CONTAINS %@ AND label CONTAINS %@", peerId,
                "cannot be recovered without a backup.",
                "Its chats, matches and likes on this device are deleted with it. Other identities stay."
            )
        ).firstMatch
        XCTAssertTrue(warning.waitForExistence(timeout: 10))
    }

    @objc
    func testRemovalConfirmationRussianAndPseudoLanguage() {
        let russian = unlockedApp()
        russian.launchArguments += ["-AppleLanguages", "(ru)", "-AppleLocale", "ru_RU"]
        russian.launch()
        createIdentityFromLaunchScreen(russian)
        russian.buttons["settings-open"].tap()
        openSettingsCategory("settings-account", in: russian)
        openSettingsCategory("settings-identities", in: russian)
        let remove = reveal(russian.buttons["settings-remove"], in: russian, fullyVisible: true)
        guard ready(remove, stableFrame: true) else { return }
        XCTAssertEqual(
            remove.label,
            "\u{423}\u{434}\u{430}\u{43b}\u{438}\u{442}\u{44c} \u{44d}\u{442}\u{443} \u{438}\u{434}\u{435}\u{43d}\u{442}\u{438}\u{447}\u{43d}\u{43e}\u{441}\u{442}\u{44c}"
        )
        guard tapVisibleControl(remove, in: russian) else { return }
        let alert = russian.alerts[
            "\u{423}\u{434}\u{430}\u{43b}\u{438}\u{442}\u{44c} \u{438}\u{434}\u{435}\u{43d}\u{442}\u{438}\u{447}\u{43d}\u{43e}\u{441}\u{442}\u{44c}?"
        ]
        XCTAssertTrue(alert.waitForExistence(timeout: 10), russian.alerts.debugDescription)
        let backupWarning =
            "\u{411}\u{435}\u{437} \u{440}\u{435}\u{437}\u{435}\u{440}\u{432}\u{43d}\u{43e}\u{439} \u{43a}\u{43e}\u{43f}\u{438}\u{438} "
            + "\u{43a}\u{43b}\u{44e}\u{447} \u{43d}\u{435}\u{43b}\u{44c}\u{437}\u{44f} \u{432}\u{43e}\u{441}\u{441}\u{442}\u{430}\u{43d}\u{43e}\u{432}\u{438}\u{442}\u{44c}."
        let localDataWarning =
            "\u{447}\u{430}\u{442}\u{44b}, \u{432}\u{437}\u{430}\u{438}\u{43c}\u{43d}\u{44b}\u{435} "
            + "\u{441}\u{438}\u{43c}\u{43f}\u{430}\u{442}\u{438}\u{438} \u{438} \u{43e}\u{442}\u{43c}\u{435}\u{442}\u{43a}\u{438}."
        let warning = alert.staticTexts.matching(
            NSPredicate(
                format: "label CONTAINS %@ AND label CONTAINS %@", backupWarning, localDataWarning)
        ).firstMatch
        XCTAssertTrue(warning.waitForExistence(timeout: 10))
        XCTAssertTrue(
            alert.buttons[
                "\u{423}\u{434}\u{430}\u{43b}\u{438}\u{442}\u{44c} \u{43d}\u{430}\u{432}\u{441}\u{435}\u{433}\u{434}\u{430}"
            ].exists)
        alert.buttons[
            "\u{41e}\u{441}\u{442}\u{430}\u{432}\u{438}\u{442}\u{44c} \u{438}\u{434}\u{435}\u{43d}\u{442}\u{438}\u{447}\u{43d}\u{43e}\u{441}\u{442}\u{44c}"
        ].tap()
        XCTAssertTrue(remove.exists)
        russian.terminate()

        assertPseudoLanguageRemoval()
    }

    private func assertPseudoLanguageRemoval() {
        let pseudo = unlockedApp()
        pseudo.launchArguments += ["-NSDoubleLocalizedStrings", "YES"]
        pseudo.launch()
        createIdentityFromLaunchScreen(pseudo)
        pseudo.buttons["settings-open"].tap()
        openSettingsCategory("settings-account", in: pseudo)
        openSettingsCategory("settings-identities", in: pseudo)
        let pseudoRemove = reveal(pseudo.buttons["settings-remove"], in: pseudo, fullyVisible: true)
        guard ready(pseudoRemove, stableFrame: true) else { return }
        XCTAssertTrue(pseudoRemove.label.hasPrefix("Remove this identity"))
        XCTAssertTrue(pseudoRemove.label.count >= 2 * "Remove this identity".count)
        guard tapVisibleControl(pseudoRemove, in: pseudo) else { return }
        let cancel = pseudo.alerts.buttons.matching(
            NSPredicate(
                format: "label BEGINSWITH %@", "Keep identity"
            )
        ).firstMatch
        XCTAssertTrue(cancel.waitForExistence(timeout: 10))
        XCTAssertTrue(cancel.isHittable)
        cancel.tap()
        pseudo.terminate()
    }
}

extension LaunchTests {
    @objc
    func testUnreadableSelectedKeyShowsRussianRecoveryWithoutReplacement() {
        let app = unlockedApp()
        app.launchArguments += [
            "--ui-test-corrupt-identity-key", "-AppleLanguages", "(ru)",
            "-AppleLocale", "ru_RU",
        ]
        app.launch()
        createIdentityFromLaunchScreen(app)
        app.buttons["settings-open"].tap()
        openSettingsCategory("settings-account", in: app)
        openSettingsCategory("settings-identities", in: app)
        let selected = app.descendants(matching: .any)["settings-active"].firstMatch
        XCTAssertTrue(selected.waitForExistence(timeout: 10), app.debugDescription)
        XCTAssertTrue(
            selected.label.contains(
                "\u{41d}\u{435} \u{443}\u{434}\u{430}\u{43b}\u{43e}\u{441}\u{44c} "
                    + "\u{43e}\u{442}\u{43a}\u{440}\u{44b}\u{442}\u{44c} "
                    + "\u{43a}\u{43b}\u{44e}\u{447}"), selected.label)
        // Rows are made only near the screen, so the absence means something only down there.
        let reviewFailure = reveal(
            app.staticTexts["settings-remove-review-failed"], in: app, readOnly: true)
        XCTAssertTrue(reviewFailure.exists)
        XCTAssertTrue(
            reviewFailure.label.hasPrefix(
                "\u{41d}\u{435} \u{443}\u{434}\u{430}\u{43b}\u{43e}\u{441}\u{44c}"))
        XCTAssertFalse(app.buttons["settings-remove"].exists)
        app.terminate()

        app.launch()
        let recovery = app.staticTexts["identity-recovery"]
        XCTAssertTrue(recovery.waitForExistence(timeout: 10))
        XCTAssertTrue(
            recovery.label.hasPrefix(
                "\u{41d}\u{435} "
                    + "\u{443}\u{434}\u{430}\u{43b}\u{43e}\u{441}\u{44c} "
                    + "\u{43e}\u{442}\u{43a}\u{440}\u{44b}\u{442}\u{44c}"))
        XCTAssertFalse(app.buttons["identity-create"].exists)
        app.buttons["identity-retry"].tap()
        XCTAssertTrue(recovery.waitForExistence(timeout: 10))
        app.terminate()
    }
}


extension LaunchTests {
    func testSettingsHubSeparatesEveryCategoryFromIdentityData() {
        let app = unlockedApp()
        app.launch()
        createIdentityFromLaunchScreen(app)
        connectLocalNode(app)
        guard app.buttons["profile-photo-add"].waitForExistence(timeout: 30) else {
            XCTFail("The connected profile editor did not open: \(app.debugDescription)")
            return
        }
        app.navigationBars.buttons.firstMatch.tap()
        reveal(app.buttons["settings-open"], in: app).tap()
        let categories = [
            "settings-appearance", "settings-privacy", "settings-notifications",
            "settings-photos", "settings-account", "settings-about",
        ]
        for id in categories {
            XCTAssertTrue(app.buttons[id].waitForExistence(timeout: 10), app.debugDescription)
        }
        let viewport = revealViewport(try? app.snapshot())
        let categoryFrames = categories.map { app.buttons[$0].frame }
        let rootBounds = categoryFrames.reduce(CGRect.null) { $0.union($1) }
        XCTAssertTrue(categoryFrames.allSatisfy { !$0.isEmpty })
        XCTAssertFalse(viewport.isEmpty)
        XCTAssertLessThanOrEqual(rootBounds.height, 2 * viewport.height)
        XCTAssertFalse(app.descendants(matching: .any)["settings-active"].exists)
        XCTAssertFalse(app.buttons["settings-create"].exists)
        XCTAssertFalse(app.buttons["settings-remove"].exists)

        let expected = [
            "settings-appearance", "send-profile-views", "message-notifications",
            "photo-download-section", "settings-identities", "settings-version",
        ]
        for (id, control) in zip(categories, expected) {
            openSettingsCategory(id, in: app)
            let back = app.buttons["settings-category-back"]
            guard ready(back) else { return }
            XCTAssertTrue(
                reveal(app.descendants(matching: .any)[control], in: app).exists,
                "missing \(control) in \(id): \(app.debugDescription)")
            back.tap()
            waitGone(back, in: app)
        }
        openSettingsCategory("settings-account", in: app)
        XCTAssertTrue(reveal(app.buttons["settings-devices"], in: app).isHittable)
        XCTAssertFalse(app.descendants(matching: .any)["settings-active"].exists)
        XCTAssertFalse(app.staticTexts["device-current"].exists)
        XCTAssertFalse(app.buttons["settings-create"].exists)
        XCTAssertFalse(app.buttons["settings-remove"].exists)
        app.terminate()
    }
}
