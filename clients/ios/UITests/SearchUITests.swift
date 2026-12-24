import XCTest

// XCUIApplication is main-actor isolated.
@MainActor
final class SearchUITests: XCTestCase {
    private let idle = "Search for a sample"
    private let loading = "Asking search nodes"
    private let ageInvalid = "Enter an age range from 18 that can match a birth date."
    private let heightInvalid = "Enter a height range within 50 to 272 cm, the lower value first."
    private let mutualUnavailable =
        "Mutual search needs your gender and a birth date that gives your exact age. "
        + "Add them to your saved profile."

    override func setUp() {
        super.setUp()
        continueAfterFailure = false
    }

    /// A sample from the local node offers its filters; bad ranges and a mutual search without a
    /// saved profile name what to fix and offer no retry, and a valid range still searches.
    func testSampleOffersFiltersThatRefuseBadRanges() {
        let app = XCUIApplication()
        // Every launch starts with the app lock skipped, so the start screen renders.
        app.launchArguments = ["--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)"]
        app.launch()
        createIdentity(app)
        connectLocalNode(app)
        openSearch(app)
        XCTAssertFalse(app.textFields["search-age-min"].exists, "filters wait for a first sample")

        runSearch(app)
        XCTAssertFalse(statusText(app).contains("No search node"), statusText(app))

        replaceSearchRange("30", in: "search-age-min", app: app, above: true)
        replaceSearchRange("20", in: "search-age-max", app: app)
        runSearch(app, expecting: ageInvalid)
        XCTAssertFalse(app.buttons["search-retry"].exists)

        replaceSearchRange("", in: "search-age-min", app: app, above: true)
        replaceSearchRange("60", in: "search-age-max", app: app)
        replaceSearchRange("190", in: "search-height-min", app: app)
        replaceSearchRange("170", in: "search-height-max", app: app)
        runSearch(app, expecting: heightInvalid)

        replaceSearchRange("", in: "search-height-min", app: app, above: true)
        replaceSearchRange("200", in: "search-height-max", app: app)
        runSearch(app)
        verifyRangeResult(app)

        flip(app.switches["search-more"], in: app, above: false)
        let smoking = app.descendants(matching: .any)["search-field-smoking"]
        XCTAssertTrue(reveal(smoking, in: app).exists, app.debugDescription)

        flip(app.switches["search-mutual"], in: app, above: true)
        runSearch(app, expecting: mutualUnavailable)
        XCTAssertFalse(app.buttons["search-retry"].exists)
        app.terminate()
    }

    /// The launch argument puts one row ahead of the local node's answer, whose sample can be empty.
    func testFoundRowOpensItsProfileAndBackKeepsTheSample() {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)", "--ui-test-found-profile",
        ]
        app.launch()
        createIdentity(app)
        connectLocalNode(app)
        openSearch(app)
        runSearch(app)
        let sample = statusText(app)

        reveal(app.buttons["result-1"], in: app).tap()
        let back = app.buttons["view-back"]
        XCTAssertTrue(back.waitForExistence(timeout: 10), app.debugDescription)
        XCTAssertTrue(app.descendants(matching: .any)["view-peer"].exists, app.debugDescription)
        XCTAssertTrue(
            reveal(app.descendants(matching: .any)["preview-name"], in: app).exists,
            app.debugDescription)
        XCTAssertFalse(app.buttons["run-search"].exists)

        reveal(back, in: app, above: true).tap()
        XCTAssertTrue(reveal(app.buttons["result-1"], in: app).exists, app.debugDescription)
        XCTAssertEqual(statusText(app), sample)
        app.terminate()
    }

    func testPublishedPhotoAppearsOnResultCardAndEmptyProfileKeepsFallback() {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
            "--ui-test-search-peers", "--ui-test-unmetered-network",
        ]
        launchPublishedOwner(app)
        reveal(app.buttons["chats-open"], in: app, timeout: 30).tap()
        reveal(app.buttons["chats-liked"], in: app).tap()
        XCTAssertTrue(app.buttons["liked-1"].waitForExistence(timeout: 150), app.debugDescription)
        app.navigationBars.buttons.element(boundBy: 0).tap()
        openSearch(app)
        runSearch(app)

        let photoRow = reveal(app.buttons["result-1"], in: app, fullyVisible: true)
        let avatar = photoRow.descendants(matching: .any)["avatar-photo"]
        XCTAssertTrue(avatar.waitForExistence(timeout: 30), app.debugDescription)
        let emptyRow = reveal(app.buttons["result-2"], in: app, fullyVisible: true)
        XCTAssertFalse(emptyRow.descendants(matching: .any)["avatar-photo"].exists)
        app.terminate()
    }

    #if IOS_UI_FIXTURES
        func testPassedProfileCanBeRestoredFromSettings() {
            let app = XCUIApplication()
            app.launchArguments = [
                "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
                "--ui-test-place-sample", "-AppleLanguages", "(en)", "-AppleLocale", "en_US",
            ]
            app.launch()
            defer { app.terminate() }
            createIdentity(app)
            connectLocalNode(app)
            openSearch(app)
            runSearch(app)

            let result = reveal(app.buttons["result-1"], in: app, fullyVisible: true)
            guard ready(result) else { return }
            result.tap()
            let pass = reveal(app.buttons["view-pass"], in: app, fullyVisible: true)
            guard ready(pass) else { return }
            pass.tap()
            guard ready(app.buttons["view-unpass"], timeout: 30) else { return }

            app.terminate()
            guard app.wait(for: .notRunning, timeout: 10) else {
                return XCTFail("The app did not terminate")
            }
            app.launch()
            let home = app.staticTexts["app-ready"]
            guard home.waitForExistence(timeout: 60) else {
                return XCTFail("The identity did not reopen: \(app.debugDescription)")
            }
            openSettingsCategory("settings-open", in: app)
            openSettingsCategory("settings-privacy", in: app)
            openSettingsCategory("settings-passed", in: app)
            let undo = reveal(app.buttons["unpass-1"], in: app, fullyVisible: true)
            guard ready(undo) else { return }
            undo.tap()
            let empty = app.staticTexts["passed-none"]
            guard empty.waitForExistence(timeout: 30) else {
                return XCTFail("The passed list did not clear: \(app.debugDescription)")
            }
            XCTAssertFalse(undo.exists)
        }

        func testPlaceNarrowsTheNodeSampleAndResolvesTheFoundProfileName() {
            let app = XCUIApplication()
            app.launchArguments = [
                "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
                "--ui-test-place-sample", "-AppleLanguages", "(en)", "-AppleLocale", "en_US",
            ]
            app.launch()
            createIdentity(app)
            connectLocalNode(app)
            openSearch(app)
            runSearch(app)

            guard selectGermany(in: app, from: app.buttons["search-country"], above: true) else {
                return
            }
            runSearch(app)
            XCTAssertTrue(statusText(app).hasSuffix(": 2"))

            let place = app.textFields["search-place"]
            revealEditable(place, in: app)
            place.tap()
            typeSlowly("Berl", into: place)
            reveal(app.buttons["place-2950159"], in: app).tap()
            waitForProfileKeyboardDismissal(app)
            runSearch(app)
            XCTAssertTrue(statusText(app).hasSuffix(": 1"))

            reveal(app.buttons["result-1"], in: app).tap()
            let row = app.descendants(matching: .any)["preview-place"]
            XCTAssertTrue(reveal(row, in: app).label.contains("Berlin"), app.debugDescription)
        }

        func testEmployerModesFilterTheVerifiedSampleAndShowThePrivacyNotice() {
            let app = XCUIApplication()
            app.launchArguments = [
                "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
                "--ui-test-employer-sample", "-AppleLanguages", "(en)", "-AppleLocale", "en_US",
            ]
            app.launch()
            createIdentity(app)
            connectLocalNode(app)
            openSearch(app)
            runSearch(app)
            XCTAssertEqual(statusText(app), "Verified profiles in this sample: 3")
            let notice = app.staticTexts["search-employer-notice"]
            XCTAssertTrue(
                reveal(notice, in: app, above: true).label.contains(
                    "only hides results on your device"))

            selectEmployer("Same company as typed below", in: app)
            type(" acme corp ", into: "search-company", in: app)
            app.textFields["search-company"].typeText("\n")
            waitForProfileKeyboardDismissal(app)
            runSearch(app)
            XCTAssertEqual(statusText(app), "Verified profiles in this sample: 1")
            assertCountry("Germany", row: 1, in: app)

            selectEmployer("Hide companies typed below", in: app)
            let field = app.textViews["search-company-entry"]
            let entry = reveal(field, in: app, above: true)
            entry.tap()
            entry.typeText("Unlisted; Inc\nAcme Corp")
            reveal(app.buttons["search-company-add"], in: app).tap()
            waitForProfileKeyboardDismissal(app)
            runSearch(app)
            XCTAssertEqual(statusText(app), "Verified profiles in this sample: 2")
            assertCountry("Italy", row: 1, in: app)
            assertCountry("France", row: 2, in: app)

            reveal(app.buttons["search-company-remove-1"], in: app, above: true).tap()
            runSearch(app)
            XCTAssertEqual(statusText(app), "Verified profiles in this sample: 3")
            selectEmployer("Any employer", in: app)
            runSearch(app)
            XCTAssertEqual(statusText(app), "Verified profiles in this sample: 3")
        }

        private func selectEmployer(_ option: String, in app: XCUIApplication) {
            reveal(app.descendants(matching: .any)["search-employer"], in: app, above: true).tap()
            let choice = app.descendants(matching: .any).matching(
                NSPredicate(format: "label == %@", option)
            ).firstMatch
            XCTAssertTrue(choice.waitForExistence(timeout: 10), app.debugDescription)
            choice.tap()
        }

        private func assertCountry(_ country: String, row: Int, in app: XCUIApplication) {
            let result = reveal(app.buttons["result-\(row)"], in: app)
            XCTAssertTrue(result.label.contains(country) || result.staticTexts[country].exists)
        }
    #endif

    func testInterestFromPublicationMatchesCanonicalSearch() {
        let app = XCUIApplication()
        let locale = ["--app-lock-off", "-AppleLanguages", "(en)", "-AppleLocale", "en_US"]
        let ownerRoot = "--ui-test-slot-root=\(UUID().uuidString)"
        let suffix = UUID().uuidString.prefix(6)
        let canonical = "\u{E9}cole \(suffix.lowercased())"
        app.launchArguments = locale + [ownerRoot]
        app.launch()
        createIdentity(app)
        connectLocalNode(app)
        publishInterest("  E\u{301}COLE \(suffix)  ", in: app)
        app.terminate()

        app.launchArguments = locale + ["--ui-test-slot-root=\(UUID().uuidString)"]
        app.launch()
        defer { app.terminate() }
        createIdentity(app)
        connectLocalNode(app)
        openSearch(app)
        runSearch(app)

        type("unmatched \(suffix)", into: "search-interest", in: app)
        runSearch(app, expecting: "No verified matches in this sample")
        XCTAssertFalse(app.buttons["result-1"].exists)

        type("  \u{C9}COLE \(suffix)  ", into: "search-interest", in: app)
        runSearch(app, expecting: "Verified profiles in this sample: 1")
        let result = reveal(app.buttons["result-1"], in: app)
        result.tap()
        let interest = reveal(app.descendants(matching: .any)["preview-interests"], in: app)
        XCTAssertTrue(interest.label.contains(canonical), interest.debugDescription)
    }

    private func publishInterest(_ text: String, in app: XCUIApplication) {
        addProfileInterest(text, in: app)
        guard saveDraftBeforePublication(app) else { return }
        publish(app)
        let readback = app.descendants(matching: .any).matching(
            identifier: "profile-published-readback"
        ).firstMatch
        XCTAssertTrue(reveal(readback, in: app, timeout: 180).exists, app.debugDescription)
    }

    func testCancelKeepsReplacementAfterLateCompletion() {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
            "--ui-test-found-profile", "--ui-test-hold-first-search",
        ]
        app.launch()
        createIdentity(app)
        connectLocalNode(app)
        openSearch(app)

        let search = app.buttons["run-search"]
        reveal(search, in: app)
        guard ready(search) else { return }
        search.tap()
        let cancel = app.buttons["search-cancel"]
        let cancelAction = reveal(cancel, in: app)
        guard ready(cancelAction) else { return }
        XCTAssertFalse(search.isEnabled)
        cancelAction.tap()

        let status = app.descendants(matching: .any)["search-status"]
        let reset = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "label CONTAINS %@", idle), object: status)
        guard XCTWaiter.wait(for: [reset], timeout: 15) == .completed else {
            return XCTFail("Search did not return to idle: \(app.debugDescription)")
        }
        XCTAssertTrue(search.isEnabled)
        runSearch(app)
        let sample = statusText(app)
        let first = reveal(app.buttons["result-1"], in: app)
        XCTAssertTrue(first.exists, app.debugDescription)
        let replacement = first.label
        XCTAssertFalse(replacement.isEmpty)
        let release = reveal(app.buttons["search-release-fixture"], in: app, above: true)
        guard ready(release) else { return }
        release.tap()
        XCTAssertEqual(
            XCTWaiter.wait(
                for: [
                    XCTNSPredicateExpectation(
                        predicate: NSPredicate(format: "exists == false"), object: release
                    )
                ], timeout: 10), .completed, app.debugDescription)
        XCTAssertEqual(statusText(app), sample)
        XCTAssertEqual(reveal(first, in: app).label, replacement)
        app.terminate()
    }

    private func statusText(_ app: XCUIApplication) -> String {
        reveal(app.descendants(matching: .any)["search-status"], in: app, above: true).label
    }

    /// Replaces a filter's text; filters sit above the search button, so drag down to reach them.
    private func type(_ text: String, into id: String, in app: XCUIApplication) {
        let field = reveal(app.textFields[id], in: app, above: true)
        field.tap()
        // An empty field reports its placeholder, and deleting past the start does nothing.
        let old = field.value as? String ?? ""
        field.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: old.count) + text)
    }
}

private extension SearchUITests {
    func verifyRangeResult(_ app: XCUIApplication) {
        let finished = NSPredicate(
            format: "label == %@ OR label BEGINSWITH %@",
            "No verified matches in this sample", "Verified profiles in this sample:")
        let status = app.descendants(matching: .any).matching(identifier: "search-status")
        reveal(status.matching(finished).firstMatch, in: app, timeout: 60, readOnly: true)
    }
}

#if IOS_UI_FIXTURES
    extension SearchUITests {
        #if IOS_UI_FIXTURES
            @objc
            func testContinuationKeepsOriginalQueryAndOnlyAddsVerifiedRows() {
                checkContinuation(language: "en", locale: "en_US")
            }

            @objc
            func testContinuationRejectsForgedRowsAndOffersRetryInRussian() {
                checkContinuation(language: "ru", locale: "ru_RU")
            }

            private func checkContinuation(language: String, locale: String) {
                let app = XCUIApplication()
                app.launchArguments = [
                    "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
                    "-AppleLanguages", "(\(language))", "-AppleLocale", locale,
                ]
                app.launch()
                defer { app.terminate() }
                createIdentity(app)
                connectLocalNode(app, address: "127.0.0.1:33449")
                openSearch(app)

                let firstPage =
                    language == "ru"
                    ? oneSearchResultInRussian() : "Verified profiles in this sample: 1"
                runSearch(app, expecting: firstPage)
                let more = app.buttons["search-more-results"]
                XCTAssertTrue(reveal(more, in: app).exists, app.debugDescription)
                assertCountry(regionName("DE", locale: locale), row: 1, in: app)
                XCTAssertFalse(app.buttons["result-2"].exists)

                // New searches use this edit. The already-bound cursor still uses its original query.
                type("50", into: "search-age-min", in: app)
                let nextPage = reveal(more, in: app)
                guard ready(nextPage) else { return }
                nextPage.tap()

                let status = app.descendants(matching: .any)["search-status"]
                let partial =
                    language == "ru"
                    ? incompleteSearchInRussian + "2"
                    : "This sample is incomplete. Verified profiles shown: 2"
                let finished = XCTNSPredicateExpectation(
                    predicate: NSPredicate(format: "label == %@", partial),
                    object: status)
                XCTAssertEqual(
                    XCTWaiter.wait(for: [finished], timeout: 60), .completed, app.debugDescription)
                assertCountry(regionName("FR", locale: locale), row: 1, in: app)
                assertCountry(regionName("GB", locale: locale), row: 2, in: app)
                XCTAssertFalse(app.buttons["result-3"].exists)
                XCTAssertFalse(more.exists)
                let retry = language == "ru" ? retrySearchInRussian : "Show another sample"
                XCTAssertEqual(reveal(app.buttons["search-again"], in: app).label, retry)
                let failure = reveal(
                    app.staticTexts["search-failures"], in: app, above: true, readOnly: true)
                XCTAssertEqual(
                    failure.label,
                    language == "ru"
                        ? invalidSearchInRussian
                        : "Some results couldn\u{2019}t be verified and were left out. "
                            + "You can try searching again."
                )
            }

            private func oneSearchResultInRussian() -> String {
                "\u{41f}\u{440}\u{43e}\u{432}\u{435}\u{440}\u{435}\u{43d}\u{43d}\u{44b}\u{445} "
                    + "\u{43f}\u{440}\u{43e}\u{444}\u{438}\u{43b}\u{435}\u{439} \u{432} "
                    + "\u{44d}\u{442}\u{43e}\u{439} "
                    + "\u{432}\u{44b}\u{431}\u{43e}\u{440}\u{43a}\u{435}: 1"
            }

            private func regionName(_ code: String, locale: String) -> String {
                Locale(identifier: locale).localizedString(forRegionCode: code) ?? code
            }
        #endif

        @objc
        func testSearchScreensInEnglish() {
            captureSearchScreens(language: "en", locale: "en_US", button: "Search")
        }

        @objc
        func testSearchScreensInRussian() {
            captureSearchScreens(
                language: "ru", locale: "ru_RU", button: "\u{41D}\u{430}\u{439}\u{442}\u{438}")
        }

        private func captureSearchScreens(language: String, locale: String, button: String) {
            let app = XCUIApplication()
            app.launchArguments = [
                "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
                "--ui-test-place-sample", "--ui-test-search-evidence",
                "-AppleLanguages", "(\(language))", "-AppleLocale", locale,
                "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityM",
            ]
            app.launch()
            defer { app.terminate() }
            createIdentity(app)
            connectLocalNode(app)
            openSearch(app)
            let search = reveal(app.buttons["run-search"], in: app, fullyVisible: true)
            guard ready(search, stableFrame: true) else { return }
            XCTAssertEqual(search.label, button)
            let size = search.value as? String ?? "unknown"
            XCTAssertEqual(size, "accessibility-medium")
            attachSearchScreen(
                app, control: search, name: "search-form-\(language)", locale: locale, size: size)
            auditAccessibility(app, state: "search-form-\(language)")
            search.tap()
            let result = reveal(app.buttons["result-1"], in: app, timeout: 60, fullyVisible: true)
            guard ready(result, stableFrame: true) else { return }
            let resultSize = result.value as? String ?? "unknown"
            XCTAssertEqual(resultSize, "accessibility-medium")
            attachSearchScreen(
                app, control: result, name: "search-results-\(language)", locale: locale,
                size: resultSize
            )
            auditAccessibility(app, state: "search-results-\(language)")
            let country = reveal(
                app.buttons["search-country"], in: app, above: true, fullyVisible: true)
            guard ready(country, stableFrame: true) else { return }
            attachSearchScreen(
                app, control: country, name: "search-filters-\(language)", locale: locale,
                size: resultSize)
            auditAccessibility(app, state: "search-filters-\(language)")
        }

        private func attachSearchScreen(
            _ app: XCUIApplication, control: XCUIElement, name: String, locale: String, size: String
        ) {
            let frame = control.frame
            let viewport = revealViewport(try? app.snapshot())
            XCTAssertTrue(!frame.isEmpty && viewport.contains(frame))
            let geometry = XCTAttachment(
                string:
                    "element=\(frame) viewport=\(viewport) locale=\(locale) actualTextSize=\(size)")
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
