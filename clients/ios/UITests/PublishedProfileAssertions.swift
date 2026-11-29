import XCTest

@MainActor
func assertPublishedReadbackSurvivesDraftEdit(_ app: XCUIApplication) {
    let pending = app.staticTexts["profile.publishedPending"]
    let acceptedName = app.descendants(matching: .any)["preview-name"].firstMatch
    XCTAssertFalse(pending.exists)
    XCTAssertTrue(reveal(acceptedName, in: app).label.contains("Published fixture"))

    let draftName = app.textFields["profile-name"]
    revealEditable(draftName, in: app)
    draftName.tap()
    draftName.typeText(" edited")
    XCTAssertTrue((draftName.value as? String)?.contains(" edited") == true)
    XCTAssertTrue(reveal(pending, in: app).exists)

    reveal(app.buttons["profile-save"], in: app).tap()
    let status = reveal(app.staticTexts["profile-status"], in: app)
    let saved = XCTNSPredicateExpectation(
        predicate: NSPredicate(format: "label == %@", "Draft saved"), object: status)
    XCTAssertEqual(XCTWaiter.wait(for: [saved], timeout: 10), .completed)
    XCTAssertTrue(reveal(pending, in: app).exists)
    XCTAssertTrue(reveal(acceptedName, in: app).label.contains("Published fixture"))
    XCTAssertFalse(acceptedName.label.contains(" edited"))
}
