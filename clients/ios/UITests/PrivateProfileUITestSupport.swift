import XCTest

extension ChatsUITests {
    func testPrivateProfileEvidenceInEnglish() {
        checkPrivateProfileEvidence(language: "en", locale: "en_US")
    }

    func testPrivateProfileEvidenceInRussian() {
        checkPrivateProfileEvidence(language: "ru", locale: "ru_RU")
    }

    private func checkPrivateProfileEvidence(language: String, locale: String) {
        let app = openLikedPeer(
            network: "--ui-test-metered-network",
            extra: [
                "--ui-test-private-profile-evidence",
                "-AppleLanguages", "(\(language))", "-AppleLocale", locale,
                "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityM",
            ], publishedOwnerFixture: true)
        let capture: (String, XCUIElement) -> Void = { name, element in
            reveal(element, in: app, fullyVisible: true, readOnly: true)
            let sizeSource =
                name == "private-profile-note" ? app.staticTexts["view-note-title"] : nil
            self.attachStickerState(name, in: app, element: element, textSizeControl: sizeSource)
        }
        assertPrivateFavoriteRoundTrip(app, russian: language == "ru", capture: capture)
        assertPrivateNoteRoundTrip(app, russian: language == "ru", capture: capture)
        let like = reveal(app.buttons["view-like"], in: app, above: true, fullyVisible: true)
        guard ready(like, stableFrame: true) else { return }
        like.tap()
        let match = app.descendants(matching: .any)["view-match"].firstMatch
        guard match.waitForExistence(timeout: 60) else {
            return XCTFail("The reciprocal like did not show a match: \(app.debugDescription)")
        }
        capture("private-profile-match", match)
    }

    func assertPrivateFavoriteRoundTrip(
        _ app: XCUIApplication, russian: Bool = false,
        capture: ((String, XCUIElement) -> Void)? = nil
    ) {
        let add =
            russian
            ? "\u{421}\u{43e}\u{445}\u{440}\u{430}\u{43d}\u{438}\u{442}\u{44c} \u{43f}\u{440}\u{438}\u{432}\u{430}\u{442}\u{43d}\u{43e}"
            : "Save privately"
        let removeSaved =
            russian
            ? "\u{423}\u{431}\u{440}\u{430}\u{442}\u{44c} \u{438}\u{437} \u{441}\u{43e}\u{445}\u{440}\u{430}\u{43d}\u{451}\u{43d}\u{43d}\u{44b}\u{445}"
            : "Remove from saved"
        let peer = app.staticTexts["view-peer"].label
        favoriteButton(app, label: add).tap()
        _ = favoriteButton(app, label: removeSaved)
        XCTAssertTrue(reveal(app.buttons["view-like"], in: app, above: true).isEnabled)
        reveal(app.buttons["view-back"], in: app, above: true).tap()
        app.navigationBars.buttons.element(boundBy: 0).tap()
        guard openSavedCollection(app, russian: russian) else { return }
        let saved = app.buttons.matching(
            NSPredicate(
                format: "identifier BEGINSWITH %@", "saved-open-")
        ).firstMatch
        XCTAssertTrue(saved.waitForExistence(timeout: 30))
        capture?("private-profile-saved", saved)
        saved.tap()
        XCTAssertTrue(app.staticTexts["view-peer"].waitForExistence(timeout: 30))
        XCTAssertEqual(app.staticTexts["view-peer"].label, peer)
        favoriteButton(app, label: removeSaved).tap()
        favoriteButton(app, label: add).tap()
        _ = favoriteButton(app, label: removeSaved)
        reveal(app.buttons["view-back"], in: app, above: true).tap()
        guard expandSavedProfiles(app, russian: russian) else { return }
        let remove = app.buttons.matching(
            NSPredicate(
                format: "identifier BEGINSWITH %@", "saved-remove-")
        ).firstMatch
        XCTAssertTrue(remove.waitForExistence(timeout: 30))
        remove.tap()
        let empty = app.staticTexts["saved-profiles-empty"]
        XCTAssertTrue(empty.waitForExistence(timeout: 30))
        capture?("private-profile-empty", empty)
        app.navigationBars.buttons.element(boundBy: 0).tap()
        reveal(app.buttons["chats-open"], in: app).tap()
        reveal(app.buttons["liked-1"], in: app).tap()
        XCTAssertTrue(app.staticTexts["view-peer"].waitForExistence(timeout: 30))
        XCTAssertEqual(app.staticTexts["view-peer"].label, peer)
    }

    private func expandSavedProfiles(_ app: XCUIApplication, russian: Bool) -> Bool {
        let toggle = reveal(
            app.buttons["saved-profiles-toggle"], in: app, above: true, fullyVisible: true,
            readOnly: true)
        guard toggle.exists, toggle.isEnabled else {
            XCTFail("Saved profiles toggle did not become available")
            return false
        }
        // Search can retain the expanded list when returning from profile details.
        let list =
            russian
            ? "\u{441}\u{43e}\u{445}\u{440}\u{430}\u{43d}\u{451}\u{43d}\u{43d}\u{44b}\u{435} \u{43f}\u{440}\u{43e}\u{444}\u{438}\u{43b}\u{438}"
            : "saved profiles"
        let show =
            (russian ? "\u{41f}\u{43e}\u{43a}\u{430}\u{437}\u{430}\u{442}\u{44c} " : "Show ") + list
        let hide = (russian ? "\u{421}\u{43a}\u{440}\u{44b}\u{442}\u{44c} " : "Hide ") + list
        if toggle.label == show {
            guard tapVisibleButton("saved-profiles-toggle", in: app) else { return false }
        }
        let expanded = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "label == %@", hide), object: toggle)
        guard XCTWaiter.wait(for: [expanded], timeout: 10) == .completed else {
            XCTFail("Saved profiles did not expand: \(app.debugDescription)")
            return false
        }
        return true
    }

    func assertPrivateNoteRoundTrip(
        _ app: XCUIApplication, russian: Bool = false,
        capture: ((String, XCUIElement) -> Void)? = nil
    ) {
        let text = "Private Case\nLine two"
        let editor = app.textViews["view-note-text"]
        revealEditable(editor, in: app)
        guard ready(editor) else { return }
        editor.tap()
        typeSlowly(text, into: editor)
        awaitNoteValue(text, editor: editor)
        dismissKeyboard(app, button: "view-note-keyboard-dismiss")
        let save = reveal(app.buttons["view-note-save"], in: app)
        guard ready(save) else { return }
        save.tap()
        let saved =
            russian
            ? "\u{41f}\u{440}\u{438}\u{432}\u{430}\u{442}\u{43d}\u{430}\u{44f} \u{437}\u{430}\u{43c}\u{435}\u{442}\u{43a}\u{430} \u{441}\u{43e}\u{445}\u{440}\u{430}\u{43d}\u{435}\u{43d}\u{430}."
            : "Private note saved."
        awaitNoteStatus(saved, in: app)
        dismissNoteKeyboard(app)
        reveal(app.buttons["view-back"], in: app, above: true).tap()
        let liked = app.buttons["liked-1"]
        guard ready(liked, timeout: 30) else { return }
        liked.tap()
        revealEditable(editor, in: app)
        guard ready(editor) else { return }
        awaitNoteValue(text, editor: editor)
        if let capture {
            dismissNoteKeyboard(app)
            capture("private-profile-note", editor)
        }
        let clear = reveal(app.buttons["view-note-clear"], in: app)
        guard ready(clear) else { return }
        clear.tap()
        let cleared =
            russian
            ? "\u{41f}\u{440}\u{438}\u{432}\u{430}\u{442}\u{43d}\u{430}\u{44f} \u{437}\u{430}\u{43c}\u{435}\u{442}\u{43a}\u{430} \u{43e}\u{447}\u{438}\u{449}\u{435}\u{43d}\u{430}."
            : "Private note cleared."
        awaitNoteStatus(cleared, in: app)
        awaitNoteValue("", editor: editor)
        dismissNoteKeyboard(app)
    }

    private func dismissNoteKeyboard(_ app: XCUIApplication) {
        dismissKeyboard(app, button: "view-note-keyboard-dismiss")
    }

    private func awaitNoteValue(_ text: String, editor: XCUIElement) {
        let predicate =
            text.isEmpty
            ? NSPredicate(format: "enabled == true AND (value == '' OR value == nil)")
            : NSPredicate(format: "enabled == true AND value == %@", text)
        let completed = XCTNSPredicateExpectation(predicate: predicate, object: editor)
        XCTAssertEqual(XCTWaiter.wait(for: [completed], timeout: 10), .completed)
    }

    private func awaitNoteStatus(_ label: String, in app: XCUIApplication) {
        let status = reveal(app.staticTexts["view-note-status"], in: app, readOnly: true)
        let completed = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "exists == true AND label == %@", label),
            object: status)
        XCTAssertEqual(XCTWaiter.wait(for: [completed], timeout: 30), .completed)
    }

    private func favoriteButton(_ app: XCUIApplication, label: String) -> XCUIElement {
        let button = reveal(app.buttons["view-favorite-toggle"], in: app)
        let completed = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "label == %@ AND enabled == true", label), object: button
        )
        XCTAssertEqual(XCTWaiter.wait(for: [completed], timeout: 30), .completed)
        return button
    }

    private func openSavedCollection(_ app: XCUIApplication, russian: Bool) -> Bool {
        let search = app.buttons["search-open"]
        guard ready(search) else { return false }
        search.tap()
        guard search.waitForNonExistence(timeout: 10) else {
            XCTFail("Search did not open: \(app.debugDescription)")
            return false
        }
        return expandSavedProfiles(app, russian: russian)
    }
}
