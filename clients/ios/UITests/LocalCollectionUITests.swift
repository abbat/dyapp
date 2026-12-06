import XCTest

@MainActor
final class LocalCollectionUITests: XCTestCase {
    func testSavedCollectionSearchesTheCompletePeerID() {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
            "--ui-test-found-profile", "-AppleLanguages", "(en)", "-AppleLocale", "en_US",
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
    XCTAssertTrue(link.waitForExistence(timeout: 10), app.debugDescription)
    link.tap()
    XCTAssertTrue(reveal(app.buttons["run-search"], in: app).exists, app.debugDescription)
}

/// Tap Search and wait for its finished status; a failed check is reported by the caller.
@MainActor
func runSearch(_ app: XCUIApplication, expecting expected: String? = nil) {
    reveal(app.buttons["run-search"], in: app).tap()
    let status = reveal(app.descendants(matching: .any)["search-status"], in: app)
    let finished =
        expected.map { NSPredicate(format: "label == %@", $0) }
        ?? NSPredicate(
            format: "NOT (label CONTAINS %@) AND NOT (label CONTAINS %@)", "Search for a sample",
            "Asking search nodes")
    XCTAssertEqual(
        XCTWaiter.wait(
            for: [XCTNSPredicateExpectation(predicate: finished, object: status)],
            timeout: 60), .completed, app.debugDescription)
}

/// The row's centre is its label; newer iOS nests the tappable switch inside the row, older
/// iOS has none and the switch sits at the trailing edge.
@MainActor
func connectLocalNode(_ app: XCUIApplication) {
    openNetwork(app)
    XCTAssertEqual(
        XCTWaiter.wait(
            for: [
                XCTNSPredicateExpectation(
                    predicate: NSPredicate(format: "enabled == true"),
                    object: app.buttons["network-save"]
                )
            ], timeout: 10), .completed)
    let rows = app.textViews["network-bootstrap"]
    rows.tap()
    typeSlowly("127.0.0.1:33445", into: rows)
    reveal(app.buttons["network-check"], in: app).tap()
    // Continue is enabled only after a compatible node answers, in every locale.
    let next = reveal(app.buttons["network-continue"], in: app)
    XCTAssertEqual(
        XCTWaiter.wait(
            for: [
                XCTNSPredicateExpectation(
                    predicate: NSPredicate(
                        format: "exists == true AND enabled == true"),
                    object: next
                )
            ], timeout: 30), .completed)
    reveal(next, in: app, fullyVisible: true)
    guard ready(next) else { return }
    next.tap()
}

@MainActor
func createIdentity(_ app: XCUIApplication) {
    let create = app.buttons["identity-create"]
    XCTAssertTrue(create.waitForExistence(timeout: 10), app.debugDescription)
    if create.exists { create.tap() }
}

@MainActor
private func openNetwork(_ app: XCUIApplication) {
    if app.buttons["network-save"].waitForExistence(timeout: 10) { return }
    let link = app.buttons["network-edit"]
    XCTAssertTrue(link.waitForExistence(timeout: 10), app.debugDescription)
    link.tap()
    XCTAssertTrue(app.buttons["network-save"].waitForExistence(timeout: 10))
}
