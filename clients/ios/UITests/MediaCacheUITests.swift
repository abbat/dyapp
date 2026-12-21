import XCTest

extension ChatsUITests {
    func testPresenceAudienceSurvivesRestart() {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
            "-AppleLanguages", "(en)", "-AppleLocale", "en_US",
        ]
        launchPublishedOwner(app)
        defer { app.terminate() }
        openMediaCacheSettings(app, category: "settings-privacy")
        let matches = reveal(app.buttons["presence-matches"], in: app, fullyVisible: true)
        guard ready(matches) else { return }
        XCTAssertEqual(matches.label, "Matches")
        XCTAssertTrue(matches.isSelected)
        let nobody = reveal(app.buttons["presence-nobody"], in: app, fullyVisible: true)
        guard ready(nobody) else { return }
        XCTAssertEqual(nobody.label, "Nobody")
        XCTAssertFalse(nobody.isSelected)
        nobody.tap()
        let saved = XCTNSPredicateExpectation(
            predicate: NSPredicate { _, _ in nobody.isEnabled && nobody.isSelected },
            object: nobody
        )
        guard XCTWaiter.wait(for: [saved], timeout: 15) == .completed else {
            XCTFail("The activity audience did not change")
            return
        }
        app.terminate()
        guard app.wait(for: .notRunning, timeout: 15) else {
            XCTFail("DYApp did not stop before restarting the audience test")
            return
        }
        app.launch()
        openMediaCacheSettings(app, category: "settings-privacy")
        reveal(nobody, in: app, fullyVisible: true)
        guard ready(nobody) else { return }
        XCTAssertTrue(nobody.isSelected)
        XCTAssertFalse(matches.isSelected)
    }

    func testClientDiagnosticsInEnglish() {
        assertClientDiagnostics(
            language: "en", locale: "en_US", refreshLabel: "Refresh", published: true)
    }

    func testClientDiagnosticsInRussian() {
        assertClientDiagnostics(
            language: "ru", locale: "ru_RU",
            refreshLabel: "\u{41e}\u{431}\u{43d}\u{43e}\u{432}\u{438}\u{442}\u{44c}"
        )
    }

    private func assertClientDiagnostics(
        language: String, locale: String, refreshLabel: String, published: Bool = false
    ) {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
            "--ui-test-profile-evidence", "-AppleLanguages", "(\(language))",
            "-AppleLocale", locale,
            "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityM",
        ]
        if published {
            launchPublishedOwner(app)
            XCTAssertTrue(app.buttons["settings-open"].waitForExistence(timeout: 60))
        } else {
            app.launch()
            createIdentity(app)
            connectLocalNode(app)
            app.navigationBars.buttons.firstMatch.tap()
        }
        defer { app.terminate() }
        openMediaCacheSettings(app, category: "settings-about")

        let refresh = reveal(app.buttons["diagnostics-refresh"], in: app, fullyVisible: true)
        guard ready(refresh) else { return }
        XCTAssertEqual(refresh.label, refreshLabel)
        refresh.tap()
        guard ready(refresh) else { return }
        let storage = app.staticTexts["diagnostics.storage-bytes"]
        XCTAssertTrue(storage.waitForExistence(timeout: 10), app.debugDescription)
        XCTAssertGreaterThan(UInt64(storage.label) ?? 0, 0)
        if published {
            for id in ["diagnostics.received-bytes", "diagnostics.sent-bytes"] {
                let value = reveal(app.staticTexts[id], in: app, above: true)
                XCTAssertGreaterThan(UInt64(value.label) ?? 0, 0)
            }
        }
        captureDiagnostics(app, refresh: refresh, language: language, locale: locale)
    }

    private func captureDiagnostics(
        _ app: XCUIApplication, refresh: XCUIElement, language: String, locale: String
    ) {
        reveal(refresh, in: app, fullyVisible: true)
        guard ready(refresh, stableFrame: true) else { return }
        let viewport = revealViewport(try? app.snapshot())
        for key in ["received", "sent", "storage"] {
            let label = app.staticTexts["diagnostics.\(key)-label"]
            let value = app.staticTexts["diagnostics.\(key)-bytes"]
            let shown = value.exists ? value : app.staticTexts["diagnostics.\(key)-unavailable"]
            guard label.exists, shown.exists,
                viewport.contains(label.frame.union(shown.frame))
            else { return XCTFail("The diagnostics frame must show the \(key) label and value") }
        }
        captureCacheState(
            "client-diagnostics-\(language)", app: app, control: refresh, locale: locale,
            textSize: refresh.value as? String ?? "", viewport: viewport)
    }

    func testMediaCacheBudgetAndClearInEnglish() {
        assertMediaCacheSettings(
            language: "en", locale: "en_US", cancel: "Cancel", confirm: "Apply change",
            clear: "Clear cached originals"
        )
    }

    func testMediaCacheBudgetAndClearInRussian() {
        assertMediaCacheSettings(
            language: "ru", locale: "ru_RU",
            cancel: "\u{41e}\u{442}\u{43c}\u{435}\u{43d}\u{430}",
            confirm: "\u{41f}\u{440}\u{438}\u{43c}\u{435}\u{43d}\u{438}\u{442}\u{44c}",
            clear: "\u{41e}\u{447}\u{438}\u{441}\u{442}\u{438}\u{442}\u{44c} "
                + "\u{43a}\u{44d}\u{448} "
                + "\u{43e}\u{440}\u{438}\u{433}\u{438}\u{43d}\u{430}\u{43b}\u{43e}\u{432}"
        )
    }

    private func assertMediaCacheSettings(
        language: String, locale: String, cancel: String, confirm: String, clear: String
    ) {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
            "-AppleLanguages", "(\(language))", "-AppleLocale", locale,
            "--ui-test-photo-policy-evidence", "--ui-test-notifications-blocked",
            "--ui-test-media-cache-failures",
        ]
        launchPublishedOwner(app)
        defer { app.terminate() }
        openMediaCacheSettings(app)
        guard assertCacheFailureRecovery(app, russian: language == "ru") else { return }
        let textSize = capturePhotoDownloadPolicy(app, language: language, locale: locale)
        captureRetentionNote(app, language: language, locale: locale, textSize: textSize)
        guard checkPhotoAuditControls(app) else { return }

        let budget = reveal(app.textFields["media-cache-budget"], in: app, fullyVisible: true)
        guard ready(budget), let old = budget.value as? String else {
            XCTFail("The cache budget did not load")
            return
        }
        captureCacheState(
            "media-cache-settings-\(language)", app: app, control: budget,
            locale: locale, textSize: textSize)
        guard auditPhotos(app, budget: budget, language: language) else { return }
        let target = old == "10239" ? "10240" : "10239"
        guard enterCacheBudget(target, replacing: old, in: budget, app: app) else { return }
        let save = reveal(app.buttons["media-cache-save"], in: app, fullyVisible: true)
        guard ready(save) else { return }
        save.tap()
        checkBudgetSaved(app, target: target, confirm: confirm)

        checkClear(app, cancel: cancel, confirm: clear) { control in
            captureCacheState(
                "media-cache-confirmation-\(language)", app: app, control: control,
                locale: locale, textSize: textSize)
        }

        app.terminate()
        XCTAssertTrue(app.wait(for: .notRunning, timeout: 10))
        app.launchArguments.removeAll { $0 == "--ui-test-media-cache-failures" }
        app.launch()
        openMediaCacheSettings(app)
        let reopened = reveal(app.textFields["media-cache-budget"], in: app, fullyVisible: true)
        guard ready(reopened) else { return }
        XCTAssertEqual(reopened.value as? String, target)
        captureConnectedSettings(app, language: language, locale: locale)
    }

    private func enterCacheBudget(
        _ target: String, replacing old: String, in budget: XCUIElement, app: XCUIApplication
    ) -> Bool {
        budget.tap()
        let focused = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "hasKeyboardFocus == true"), object: budget)
        guard XCTWaiter.wait(for: [focused], timeout: 15) == .completed else {
            XCTFail("The cache budget field did not receive keyboard focus")
            return false
        }
        budget.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: old.count))
        typeSlowly(target, into: budget)
        guard budget.value as? String == target else {
            XCTFail("The cache budget field did not contain the requested value")
            return false
        }
        return submitCacheBudget(in: app)
    }

    private func submitCacheBudget(in app: XCUIApplication) -> Bool {
        let keyboard = app.keyboards.firstMatch
        // The simulator keyboard language can differ from the app locale.
        let russianDone = "\u{413}\u{43E}\u{442}\u{43E}\u{432}\u{43E}"
        let label = NSPredicate(format: "label ==[c] %@ OR label ==[c] %@", "Done", russianDone)
        let done = keyboard.buttons.matching(label).firstMatch
        guard ready(done, timeout: 15) else { return false }
        done.tap()
        guard keyboard.waitForNonExistence(timeout: 15) else {
            XCTFail("The cache budget keyboard stayed open after Done")
            return false
        }
        return true
    }

    private func assertCacheFailureRecovery(_ app: XCUIApplication, russian: Bool) -> Bool {
        let retry =
            russian
            ? "\u{41f}\u{43e}\u{432}\u{442}\u{43e}\u{440}\u{438}\u{442}\u{44c} \u{447}\u{442}\u{435}\u{43d}\u{438}\u{435} \u{43a}\u{44d}\u{448}\u{430}"
            : "Retry reading cache state"
        guard checkCacheRecovery(app, action: "media-cache-retry", label: retry) else {
            return false
        }

        let save = reveal(app.buttons["media-cache-save"], in: app, fullyVisible: true)
        guard ready(save) else { return false }
        save.tap()

        let refresh =
            russian
            ? "\u{41e}\u{431}\u{43d}\u{43e}\u{432}\u{438}\u{442}\u{44c} \u{434}\u{430}\u{43d}\u{43d}\u{44b}\u{435} \u{43a}\u{44d}\u{448}\u{430}"
            : "Refresh cache state"
        return checkCacheRecovery(app, action: "media-cache-refresh", label: refresh)
    }

    private func checkCacheRecovery(_ app: XCUIApplication, action: String, label: String) -> Bool {
        let button = reveal(app.buttons[action], in: app, fullyVisible: true)
        guard ready(button) else { return false }
        XCTAssertEqual(button.label, label)
        XCTAssertTrue(button.isEnabled)
        let failure = app.staticTexts["media-cache-failure"]
        XCTAssertTrue(failure.exists)
        XCTAssertTrue(failure.label.contains(label), failure.label)
        button.tap()
        // Wait at the recovery row before scrolling can remove it from the accessibility tree.
        let recovered = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "exists == false"), object: failure)
        let result = XCTWaiter.wait(for: [recovered], timeout: 30)
        XCTAssertEqual(result, .completed, "Cache recovery did not clear \(action)")
        return result == .completed
    }

    private func auditPhotos(
        _ app: XCUIApplication, budget: XCUIElement, language: String
    ) -> Bool {
        #if IOS_UI_FIXTURES
            if #available(iOS 17.0, *) {
                captureAccessibilityProbe(
                    app, type: language == "ru" ? .dynamicType : .contrast,
                    state: "settings-photos-isolated-\(language)")
                reveal(budget, in: app, fullyVisible: true)
                guard ready(budget, stableFrame: true) else { return false }
            }
        #endif
        auditAccessibility(app, state: "settings-photos-\(language)")
        return true
    }

    private func captureConnectedSettings(
        _ app: XCUIApplication, language: String, locale: String
    ) {
        let back = app.buttons["settings-category-back"]
        for (pane, setting) in [
            ("settings-privacy", "send-read-receipts"),
            ("settings-notifications", "message-notifications"),
        ] {
            guard ready(back) else { return }
            back.tap()
            waitGone(back, in: app)
            openSettingsCategory(pane, in: app)
            let control = reveal(app.switches[setting].firstMatch, in: app, fullyVisible: true)
            guard ready(control) else { return }
            captureCacheState(
                "\(pane)-\(language)", app: app, control: control, locale: locale,
                textSize: back.value as? String ?? "")
            auditAccessibility(app, state: "\(pane)-\(language)")
            if pane == "settings-privacy" {
                captureAudienceOptions(app, language: language, locale: locale, back: back)
            } else {
                captureBlockedNotices(app, language: language, locale: locale, back: back)
            }
        }
    }

    private func captureBlockedNotices(
        _ app: XCUIApplication, language: String, locale: String, back: XCUIElement
    ) {
        let allow = reveal(app.buttons["notice-allow"], in: app, fullyVisible: true, readOnly: true)
        let message = app.staticTexts["notice-blocked"]
        let viewport = revealViewport(try? app.snapshot())
        // This capture only reads the settled row. XCTest can fail hit testing a visible button.
        guard allow.exists, allow.isEnabled, message.exists, viewport.contains(message.frame),
            !message.frame.isEmpty, viewport.contains(allow.frame), !allow.frame.isEmpty
        else { return XCTFail("The instructions and Allow must be visible together") }
        let russianAllow = "\u{420}\u{430}\u{437}\u{440}\u{435}\u{448}\u{438}\u{442}\u{44c}"
        let label = language == "en" ? "Allow" : russianAllow
        XCTAssertEqual(allow.label, label)
        XCTAssertTrue(message.label.contains(label))
        captureCacheState(
            "settings-notifications-blocked-\(language)", app: app, control: allow, locale: locale,
            textSize: back.value as? String ?? "", viewport: viewport)
    }

    private func captureAudienceOptions(
        _ app: XCUIApplication, language: String, locale: String, back: XCUIElement
    ) {
        for option in ["matches", "nobody"] {
            let id = "presence-\(option)"
            let control = reveal(app.buttons[id], in: app, fullyVisible: true)
            guard ready(control), selectForCapture(control) else { return }
            captureCacheState(
                "\(id)-\(language)", app: app, control: control, locale: locale,
                textSize: back.value as? String ?? "")
        }
        let hint = reveal(
            app.staticTexts["presence-hint"], in: app, fullyVisible: true, readOnly: true)
        let viewport = revealViewport(try? app.snapshot())
        guard hint.exists, revealFits(hint.frame, in: viewport) else {
            return XCTFail("The activity privacy explanation must be fully visible")
        }
        captureCacheState(
            "presence-hint-\(language)", app: app, control: hint, locale: locale,
            textSize: back.value as? String ?? "", viewport: viewport)
    }

    private func checkBudgetSaved(_ app: XCUIApplication, target: String, confirm: String) {
        let limit = reveal(
            app.staticTexts["media-cache-saved-limit"], in: app, above: true
        )
        let saved = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "label CONTAINS %@", "\(target) MiB."),
            object: limit
        )
        let outcome = XCTNSPredicateExpectation(
            predicate: NSPredicate { _, _ in
                app.alerts.firstMatch.exists || limit.label.contains("\(target) MiB.")
            },
            object: app
        )
        guard XCTWaiter.wait(for: [outcome], timeout: 15) == .completed else {
            return XCTFail(
                "Budget save produced neither confirmation nor readback: \(app.debugDescription)"
            )
        }
        let confirmBudget = app.alerts.buttons[confirm]
        if app.alerts.firstMatch.exists {
            guard ready(confirmBudget) else { return }
            confirmBudget.tap()
        }
        XCTAssertEqual(XCTWaiter.wait(for: [saved], timeout: 15), .completed, app.debugDescription)
    }

    private func capturePhotoDownloadPolicy(
        _ app: XCUIApplication, language: String, locale: String
    ) -> String {
        let policy = app.buttons["photo-policy-by-network"].firstMatch
        // Cache recovery leaves the form below the policy rows. The option itself
        // materializes only after the policy has loaded.
        reveal(policy, in: app, above: true, fullyVisible: true, readOnly: true)
        guard ready(policy) else { return "unknown" }
        let expected =
            language == "ru"
            ? "\u{41a}\u{440}\u{43e}\u{43c}\u{435} \u{43b}\u{438}\u{43c}\u{438}\u{442}\u{43d}\u{43e}\u{439}"
                + " \u{438}\u{43b}\u{438} \u{43d}\u{435}\u{438}\u{437}\u{432}\u{435}\u{441}\u{442}\u{43d}\u{43e}\u{439}"
                + " \u{441}\u{435}\u{442}\u{438}"
            : "Unless the network is metered or unknown"
        XCTAssertTrue(policy.label.contains(expected), policy.label)
        XCTAssertTrue(policy.isSelected)
        let size = policy.value as? String ?? "unknown"
        captureCacheState(
            "photo-download-policy-\(language)", app: app, control: policy,
            locale: locale, textSize: size)
        for choice in ["always", "on-tap"] {
            let option = reveal(
                app.buttons["photo-policy-\(choice)"], in: app, fullyVisible: true)
            guard ready(option), selectForCapture(option) else { return "unknown" }
            captureCacheState(
                "photo-download-\(choice)-\(language)", app: app, control: option,
                locale: locale, textSize: option.value as? String ?? "unknown")
        }
        return size
    }

    private func checkPhotoAuditControls(_ app: XCUIApplication) -> Bool {
        let lock = app.buttons["lock-settings"]
        guard ready(lock, stableFrame: true), revealFits(lock.frame, in: app.frame) else {
            XCTFail("The App lock footer must fit its full control")
            return false
        }
        let retention = app.descendants(matching: .any)["media-cache-retention"].firstMatch
        reveal(retention, in: app, fullyVisible: true, readOnly: true)
        guard retention.exists, revealFits(retention.frame, in: revealViewport(try? app.snapshot()))
        else {
            XCTFail("The cache retention switch must fit its full row")
            return false
        }
        return true
    }

    private func captureRetentionNote(
        _ app: XCUIApplication, language: String, locale: String, textSize: String
    ) {
        let note = reveal(
            app.staticTexts["photo-retention-note"], in: app, fullyVisible: true, readOnly: true)
        guard note.exists else { return }
        captureCacheState(
            "photo-retention-note-\(language)", app: app, control: note,
            locale: locale, textSize: textSize, viewport: revealViewport(try? app.snapshot()))
    }

    private func selectForCapture(_ option: XCUIElement) -> Bool {
        if option.isSelected { return true }
        option.tap()
        let selected = XCTNSPredicateExpectation(
            predicate: NSPredicate { _, _ in option.isEnabled && option.isSelected },
            object: option
        )
        let result = XCTWaiter.wait(for: [selected], timeout: 15)
        XCTAssertEqual(result, .completed, "Option did not become selected: \(option.identifier)")
        return result == .completed
    }

    /// The Photos pane reports its native size; the system alert can hide that pane from XCTest.
    private func captureCacheState(
        _ name: String, app: XCUIApplication, control: XCUIElement,
        locale: String, textSize: String, viewport: CGRect? = nil
    ) {
        let frame = control.frame
        let viewport = viewport ?? app.frame
        XCTAssertEqual(textSize, "accessibility-medium")
        XCTAssertTrue(!frame.isEmpty && viewport.contains(frame))
        let image = XCTAttachment(screenshot: app.screenshot())
        image.name = name
        image.lifetime = .keepAlways
        add(image)
        let geometry = XCTAttachment(
            string: "element=\(frame) viewport=\(viewport) "
                + "locale=\(locale) actualTextSize=\(textSize)")
        geometry.name = "\(name)-geometry"
        geometry.lifetime = .keepAlways
        add(geometry)
    }

    private func checkClear(
        _ app: XCUIApplication, cancel: String, confirm: String,
        capture: (XCUIElement) -> Void
    ) {
        let clear = reveal(app.buttons["media-cache-clear"], in: app, fullyVisible: true)
        guard clear.exists, clear.isEnabled,
            let screen = try? app.snapshot(), revealFits(clear.frame, in: revealViewport(screen))
        else {
            return XCTFail("Clear cache is outside the visible settings form")
        }
        let frame = clear.frame
        let origin = app.frame.origin
        app.coordinate(withNormalizedOffset: .zero).withOffset(
            CGVector(dx: frame.midX - origin.x, dy: frame.midY - origin.y)
        ).tap()
        let cancelButton = app.alerts.buttons[cancel]
        guard ready(cancelButton) else { return }
        capture(cancelButton)
        cancelButton.tap()
        let dismissed = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "exists == false"),
            object: app.alerts.firstMatch
        )
        guard XCTWaiter.wait(for: [dismissed], timeout: 10) == .completed else {
            XCTFail("The cache confirmation was still open after cancellation")
            return
        }
        reveal(clear, in: app, fullyVisible: true)
        guard ready(clear) else { return }
        clear.tap()
        let confirmButton = app.alerts.buttons[confirm]
        guard ready(confirmButton) else { return }
        confirmButton.tap()
        guard ready(clear) else { return }
    }

    private func openMediaCacheSettings(
        _ app: XCUIApplication, category: String = "settings-photos"
    ) {
        let settings = app.buttons["settings-open"]
        guard ready(settings, timeout: 30) else { return }
        settings.tap()
        openSettingsCategory(category, in: app)
    }
}
