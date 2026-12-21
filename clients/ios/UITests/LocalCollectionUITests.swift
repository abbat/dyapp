import XCTest

@MainActor
final class LocalCollectionUITests: XCTestCase {
    func testSavedCollectionSearchesTheCompletePeerID() {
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
        let result = reveal(app.buttons["result-1"], in: app, fullyVisible: true)
        guard ready(result) else { return }
        result.tap()
        let details = app.staticTexts["view-peer"]
        guard details.waitForExistence(timeout: 30) else {
            XCTFail("The selected search result did not open: \(app.debugDescription)")
            return
        }
        let peerLabel = details.label
        let prefix = "Peer ID: "
        guard peerLabel.hasPrefix(prefix), peerLabel.count > prefix.count else {
            XCTFail("The selected result did not expose a complete peer ID: \(peerLabel)")
            return
        }
        let peer = String(peerLabel.dropFirst(prefix.count))
        guard saveOpenProfile(app) else { return }
        reveal(app.buttons["view-back"], in: app).tap()
        reveal(app.buttons["saved-profiles-toggle"], in: app).tap()
        assertSavedPeer(app, peer: peer, label: peerLabel)
        app.terminate()
    }

    private func saveOpenProfile(_ app: XCUIApplication) -> Bool {
        let favorite = reveal(app.buttons["view-favorite-toggle"], in: app, fullyVisible: true)
        guard ready(favorite) else { return false }
        XCTAssertEqual(favorite.label, "Save privately")
        favorite.tap()
        let saved = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "enabled == true AND label == %@", "Remove from saved"),
            object: favorite)
        guard XCTWaiter.wait(for: [saved], timeout: 30) == .completed else {
            XCTFail("The profile did not become saved: \(app.debugDescription)")
            return false
        }
        return true
    }

    private func assertSavedPeer(_ app: XCUIApplication, peer: String, label: String) {
        let row = app.buttons["saved-open-\(peer)"]
        XCTAssertTrue(row.waitForExistence(timeout: 30), app.debugDescription)

        let query = revealEditable(app.textFields["saved-profiles-query"], in: app)
        query.tap()
        typeSlowly("not-a-peer", into: query)
        XCTAssertTrue(app.staticTexts["saved-profiles-empty"].waitForExistence(timeout: 10))
        XCTAssertFalse(row.exists)
        query.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: 10))
        typeSlowly(peer, into: query)
        XCTAssertTrue(row.waitForExistence(timeout: 10), app.debugDescription)
        reveal(app.buttons["saved-profiles-refresh"], in: app).tap()
        XCTAssertTrue(row.waitForExistence(timeout: 30), app.debugDescription)
        row.tap()
        XCTAssertTrue(app.staticTexts["view-peer"].waitForExistence(timeout: 30))
        XCTAssertEqual(app.staticTexts["view-peer"].label, label)
    }
}


/// Continue opens the profile form over the start screen, so step back to the search link.
@MainActor
func openSearch(_ app: XCUIApplication) {
    if app.descendants(matching: .any)["profile-field-gender"].waitForExistence(timeout: 10) {
        app.navigationBars.buttons.element(boundBy: 0).tap()
    }
    let link = app.buttons["search-open"]
    reveal(link, in: app, fullyVisible: true, readOnly: true)
    guard tapVisibleControl(link, in: app) else { return }
    // The top of Search can materialize before the submit button lower in the form.
    let destination = app.buttons["saved-profiles-toggle"]
    guard destination.waitForExistence(timeout: 10) else {
        failControl(destination, in: app, "Search did not open after tapping the entry")
        return
    }
    XCTAssertTrue(reveal(app.buttons["run-search"], in: app).exists, app.debugDescription)
}

/// Tap Search and wait for its finished status; a failed check is reported by the caller.
@MainActor
func runSearch(_ app: XCUIApplication, expecting expected: String? = nil) {
    let submit = app.buttons["run-search"]
    reveal(submit, in: app, fullyVisible: true, readOnly: true)
    guard tapVisibleControl(submit, in: app) else { return }
    // A loading row can be replaced while the form resets its scroll position.
    // Keep revealing the finished row until both its label and geometry are ready.
    let finished =
        expected.map { NSPredicate(format: "label == %@", $0) }
        ?? NSPredicate(
            format: "NOT (label CONTAINS %@) AND NOT (label CONTAINS %@)", "Search for a sample",
            "Asking search nodes")
    let statuses = app.descendants(matching: .any).matching(identifier: "search-status")
    reveal(statuses.matching(finished).firstMatch, in: app, timeout: 60, readOnly: true)
}

@MainActor
func replaceSearchRange(
    _ text: String, in identifier: String, app: XCUIApplication, above: Bool = false
) {
    let field = revealEditable(app.textFields[identifier], in: app, above: above)
    field.tap()
    let focused = XCTNSPredicateExpectation(
        predicate: NSPredicate(format: "hasKeyboardFocus == true"), object: field)
    guard XCTWaiter.wait(for: [focused], timeout: 15) == .completed else {
        return failControl(field, in: app, "Range field did not receive keyboard focus")
    }

    let old = field.value as? String ?? ""
    if !old.isEmpty, old != field.placeholderValue {
        field.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: old.count))
        guard verifyRangeValue("", field: field, app: app) else { return }
    }
    if !text.isEmpty { typeSlowly(text, into: field) }
    _ = verifyRangeValue(text, field: field, app: app)
}

@MainActor
private func verifyRangeValue(
    _ expected: String, field: XCUIElement, app: XCUIApplication
) -> Bool {
    let entered = XCTNSPredicateExpectation(
        predicate: NSPredicate { _, _ in
            guard field.exists else { return false }
            let value = field.value as? String ?? ""
            return value == expected || (expected.isEmpty && value == field.placeholderValue)
        }, object: field)
    guard XCTWaiter.wait(for: [entered], timeout: 15) == .completed else {
        failControl(field, in: app, "Range field did not contain the requested value")
        return false
    }
    return true
}

@MainActor
func selectGermany(in app: XCUIApplication, from country: XCUIElement, above: Bool = false)
    -> Bool
{
    reveal(country, in: app, above: above, fullyVisible: true, readOnly: true)
    guard tapVisibleControl(country, in: app) else { return false }
    let filter = app.textFields["country-search"]
    guard ready(filter) else { return false }
    filter.tap()
    filter.typeText("Germany")
    let match = reveal(app.buttons["country-DE"], in: app, fullyVisible: true, readOnly: true)
    guard tapVisibleControl(match, in: app) else { return false }
    guard filter.waitForNonExistence(timeout: 15) else {
        XCTFail("The country picker did not close: \(app.debugDescription)")
        return false
    }
    guard app.keyboards.firstMatch.waitForNonExistence(timeout: 15) else {
        XCTFail("The country filter keyboard did not dismiss: \(app.debugDescription)")
        return false
    }
    guard country.waitForExistence(timeout: 15) else {
        XCTFail("The form did not return after selecting a country: \(app.debugDescription)")
        return false
    }
    return true
}

#if IOS_UI_FIXTURES
    extension SearchUITests {
        @objc
        func testEmptySearchExplainsWhatToChangeInEnglishAndRussian() {
            assertSearchPresentation(
                port: 33_450, language: "en", locale: "en_US",
                status: "No verified matches in this sample",
                detail: "Change a filter, then search again."
            )
            assertSearchPresentation(
                port: 33_450, language: "ru", locale: "ru_RU",
                status: "\u{412} \u{44D}\u{442}\u{43E}\u{439} "
                    + "\u{432}\u{44B}\u{431}\u{43E}\u{440}\u{43A}\u{435} \u{43D}\u{435}\u{442} "
                    + "\u{43F}\u{440}\u{43E}\u{432}\u{435}\u{440}\u{435}\u{43D}\u{43D}\u{44B}\u{445} "
                    + "\u{441}\u{43E}\u{432}\u{43F}\u{430}\u{434}\u{435}\u{43D}\u{438}\u{439}",
                detail: "\u{418}\u{437}\u{43C}\u{435}\u{43D}\u{438}\u{442}\u{435} "
                    + "\u{43E}\u{434}\u{438}\u{43D} \u{438}\u{437} "
                    + "\u{444}\u{438}\u{43B}\u{44C}\u{442}\u{440}\u{43E}\u{432} \u{438} "
                    + "\u{43F}\u{43E}\u{432}\u{442}\u{43E}\u{440}\u{438}\u{442}\u{435} "
                    + "\u{43F}\u{43E}\u{438}\u{441}\u{43A}."
            )
        }

        @objc
        func testMalformedSearchOffersRetryInEnglishAndRussian() {
            assertSearchPresentation(
                port: 33_451, language: "en", locale: "en_US",
                status: "This sample is incomplete. Verified profiles shown: 0",
                detail: "Some results couldn\u{2019}t be verified and were left out. "
                    + "You can try searching again.",
                retry: "Show another sample"
            )
            assertSearchPresentation(
                port: 33_451, language: "ru", locale: "ru_RU",
                status: incompleteSearchInRussian + "0",
                detail: invalidSearchInRussian,
                retry: retrySearchInRussian
            )
        }

        @objc
        func testTimedOutSearchOffersRetryInEnglishAndRussian() {
            assertSearchPresentation(
                port: 33_452, language: "en", locale: "en_US",
                status: "This sample is incomplete. Verified profiles shown: 0",
                detail: "Part of the search took too long. You can try searching again.",
                retry: "Show another sample"
            )
            assertSearchPresentation(
                port: 33_452, language: "ru", locale: "ru_RU",
                status: incompleteSearchInRussian + "0",
                detail:
                    "\u{427}\u{430}\u{441}\u{442}\u{44C} \u{43F}\u{43E}\u{438}\u{441}\u{43A}\u{430} "
                    + "\u{437}\u{430}\u{43D}\u{44F}\u{43B}\u{430} "
                    + "\u{441}\u{43B}\u{438}\u{448}\u{43A}\u{43E}\u{43C} "
                    + "\u{43C}\u{43D}\u{43E}\u{433}\u{43E} "
                    + "\u{432}\u{440}\u{435}\u{43C}\u{435}\u{43D}\u{438}. \u{412}\u{44B} "
                    + "\u{43C}\u{43E}\u{436}\u{435}\u{442}\u{435} "
                    + "\u{43F}\u{43E}\u{432}\u{442}\u{43E}\u{440}\u{438}\u{442}\u{44C} "
                    + "\u{43F}\u{43E}\u{438}\u{441}\u{43A}.",
                retry: retrySearchInRussian
            )
        }
    }
#endif

let invalidSearchInRussian =
    "\u{41D}\u{435}\u{43A}\u{43E}\u{442}\u{43E}\u{440}\u{44B}\u{435} "
    + "\u{440}\u{435}\u{437}\u{443}\u{43B}\u{44C}\u{442}\u{430}\u{442}\u{44B} "
    + "\u{43D}\u{435} \u{443}\u{434}\u{430}\u{43B}\u{43E}\u{441}\u{44C} "
    + "\u{43F}\u{440}\u{43E}\u{432}\u{435}\u{440}\u{438}\u{442}\u{44C}, "
    + "\u{43F}\u{43E}\u{44D}\u{442}\u{43E}\u{43C}\u{443} \u{43E}\u{43D}\u{438} "
    + "\u{43D}\u{435} \u{43F}\u{43E}\u{43A}\u{430}\u{437}\u{430}\u{43D}\u{44B}. "
    + "\u{412}\u{44B} \u{43C}\u{43E}\u{436}\u{435}\u{442}\u{435} "
    + "\u{43F}\u{43E}\u{432}\u{442}\u{43E}\u{440}\u{438}\u{442}\u{44C} "
    + "\u{43F}\u{43E}\u{438}\u{441}\u{43A}."

let incompleteSearchInRussian =
    "\u{412}\u{44b}\u{431}\u{43e}\u{440}\u{43a}\u{430} "
    + "\u{43d}\u{435}\u{43f}\u{43e}\u{43b}\u{43d}\u{430}\u{44f}. "
    + "\u{41f}\u{43e}\u{43a}\u{430}\u{437}\u{430}\u{43d}\u{43e} "
    + "\u{43f}\u{440}\u{43e}\u{432}\u{435}\u{440}\u{435}\u{43d}\u{43d}\u{44b}\u{445} "
    + "\u{43f}\u{440}\u{43e}\u{444}\u{438}\u{43b}\u{435}\u{439}: "
let retrySearchInRussian =
    "\u{41f}\u{43e}\u{43a}\u{430}\u{437}\u{430}\u{442}\u{44c} "
    + "\u{434}\u{440}\u{443}\u{433}\u{443}\u{44e} "
    + "\u{432}\u{44b}\u{431}\u{43e}\u{440}\u{43a}\u{443}"

@MainActor
private func assertSearchPresentation(
    port: Int, language: String, locale: String,
    status: String, detail: String, retry: String? = nil
) {
    let app = XCUIApplication()
    app.launchArguments = [
        "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
        "-AppleLanguages", "(\(language))", "-AppleLocale", locale,
    ]
    app.launch()
    defer { app.terminate() }
    createIdentity(app)
    connectLocalNode(app, address: "127.0.0.1:\(port)")
    openSearch(app)
    runSearch(app, expecting: status)
    XCTAssertTrue(reveal(app.staticTexts[detail], in: app, readOnly: true).exists)
    let again = app.buttons["search-again"]
    if let retry {
        XCTAssertEqual(reveal(again, in: app).label, retry)
    } else {
        XCTAssertFalse(again.exists)
    }
}

/// The row's centre is its label; newer iOS nests the tappable switch inside the row, older
/// iOS has none and the switch sits at the trailing edge.
@MainActor
func connectLocalNode(_ app: XCUIApplication, address: String = "127.0.0.1:33445") {
    guard openNetwork(app) else { return }
    connectLoopbackEditor(app, address: address)
}

@MainActor
func enterBootstrapRows(_ text: String, in app: XCUIApplication, above: Bool = false) -> Bool {
    let rows = revealEditable(app.textViews["network-bootstrap"], in: app, above: above)
    guard ready(rows) else { return false }
    rows.tap()
    let focused = XCTNSPredicateExpectation(
        predicate: NSPredicate(format: "hasKeyboardFocus == true"), object: rows)
    guard XCTWaiter.wait(for: [focused], timeout: 15) == .completed else {
        XCTFail("Bootstrap editor did not receive focus: \(app.debugDescription)")
        return false
    }
    typeSlowly(text, into: rows)
    let entered = XCTNSPredicateExpectation(
        predicate: NSPredicate(format: "value == %@", text), object: rows)
    guard XCTWaiter.wait(for: [entered], timeout: 15) == .completed else {
        XCTFail("The native editor did not contain the requested rows: \(app.debugDescription)")
        return false
    }
    return true
}

@MainActor
func connectLoopbackEditor(_ app: XCUIApplication, address: String = "127.0.0.1:33445") {
    guard enterBootstrapRows(address, in: app) else { return }
    let check = reveal(app.buttons["network-check"], in: app, fullyVisible: true)
    guard ready(check) else { return }
    guard
        loopbackTransition(
            .answer,
            {
                check.tap()
                let status = reveal(
                    app.staticTexts["network-check-status"], in: app, readOnly: true)
                return waitForLoopbackAnswer(app, status: status, check: check)
            })
    else {
        XCTFail("Bootstrap check did not report a compatible node: \(app.debugDescription)")
        return
    }
    let keyboard = app.keyboards.firstMatch
    guard loopbackTransition(.keyboard, { keyboard.waitForNonExistence(timeout: 15) }) else {
        XCTFail("Bootstrap keyboard did not dismiss: \(app.debugDescription)")
        return
    }
    let next = app.buttons["network-continue"]
    _ = loopbackTransition(.continueSetup) {
        reveal(next, in: app, fullyVisible: true, readOnly: true)
        guard tapVisibleButton("network-continue", in: app) else { return false }
        let dismissed = next.waitForNonExistence(timeout: 60)
        XCTAssertTrue(dismissed, app.debugDescription)
        return dismissed
    }
}

enum LoopbackTransition: String {
    case editor = "loopback-editor"
    case answer = "loopback-answer"
    case keyboard = "loopback-keyboard"
    case continueSetup = "loopback-continue"
}

@MainActor
func loopbackTransition(_ transition: LoopbackTransition, _ action: () -> Bool) -> Bool {
    XCTContext.runActivity(named: "UI_SMOKE_TRANSITION:\(transition.rawValue):start") { _ in }
    let completed = action()
    let phase = completed ? "done" : "error"
    XCTContext.runActivity(named: "UI_SMOKE_TRANSITION:\(transition.rawValue):\(phase)") { _ in }
    return completed
}

private func noCompatibleNodeMessage(language: String) -> String {
    if language == "ru" {
        return "\u{41d}\u{435} \u{443}\u{434}\u{430}\u{43b}\u{43e}\u{441}\u{44c} "
            + "\u{43f}\u{43e}\u{434}\u{43a}\u{43b}\u{44e}\u{447}\u{438}\u{442}\u{44c}\u{441}\u{44f} \u{43f}\u{43e} "
            + "\u{44d}\u{442}\u{438}\u{43c} \u{430}\u{434}\u{440}\u{435}\u{441}\u{430}\u{43c}."
    }
    return "The check couldn\u{2019}t connect using these addresses."
}

@MainActor
func waitForFailedNetworkCheck(in app: XCUIApplication, language: String = "en") -> Bool {
    let status = reveal(app.staticTexts["network-check-status"], in: app, readOnly: true)
    let completed = XCTNSPredicateExpectation(
        predicate: NSPredicate(
            format: "label BEGINSWITH %@", noCompatibleNodeMessage(language: language)),
        object: status)
    let result = XCTWaiter.wait(for: [completed], timeout: 30)
    XCTAssertEqual(result, .completed, status.debugDescription)
    return result == .completed
}

@MainActor
private func waitForLoopbackAnswer(
    _ app: XCUIApplication, status: XCUIElement, check: XCUIElement
) -> Bool {
    let answered =
        app.launchArguments.contains("(ru)")
        ? "\u{421}\u{43E}\u{432}\u{43C}\u{435}\u{441}\u{442}\u{438}\u{43C}\u{44B}\u{439} \u{443}\u{437}\u{435}\u{43B} \u{43E}\u{442}\u{432}\u{435}\u{442}\u{438}\u{43B}."
        : "A compatible node answered."
    let unanswered = noCompatibleNodeMessage(
        language: app.launchArguments.contains("(ru)") ? "ru" : "en")
    let deadline = Date().addingTimeInterval(30)
    for _ in 0..<6 {
        let remaining = deadline.timeIntervalSinceNow
        if remaining <= 0 { return false }
        let completed = XCTNSPredicateExpectation(
            predicate: NSPredicate { _, _ in
                status.label.hasPrefix(answered) || status.label.hasPrefix(unanswered)
            }, object: status)
        guard XCTWaiter.wait(for: [completed], timeout: remaining) == .completed else {
            return false
        }
        if status.label.hasPrefix(answered) { return true }
        check.tap()
    }
    return false
}

@MainActor
func createIdentity(_ app: XCUIApplication) {
    let create = app.buttons["identity-create"]
    XCTAssertTrue(create.waitForExistence(timeout: 10), app.debugDescription)
    if create.exists { create.tap() }
}

@MainActor
private func openNetwork(_ app: XCUIApplication) -> Bool {
    let editor = app.textViews["network-bootstrap"]
    let link = app.buttons["network-edit"]
    let opened = XCTNSPredicateExpectation(
        predicate: NSPredicate { _, _ in editor.exists || link.exists }, object: app)
    guard XCTWaiter.wait(for: [opened], timeout: 30) == .completed else {
        XCTFail("No network editor or network entry appeared: \(app.debugDescription)")
        return false
    }
    if !editor.exists {
        guard ready(link) else { return false }
        link.tap()
    }
    guard editor.waitForExistence(timeout: 15) else {
        XCTFail("Network editor did not appear: \(app.debugDescription)")
        return false
    }
    return true
}
