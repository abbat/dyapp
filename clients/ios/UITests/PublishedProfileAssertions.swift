import XCTest

@MainActor
func assertPublishedReadbackSurvivesDraftEdit(_ app: XCUIApplication) {
    let pending = app.descendants(matching: .any)
        .matching(identifier: "profile-published-readback")
        .matching(
            NSPredicate(format: "label CONTAINS %@", "newer local changes remain unpublished")
        )
        .firstMatch
    // SwiftUI exposes the readback under its container identifier on the native runner.
    let acceptedName = app.descendants(matching: .any)
        .matching(identifier: "profile-published-readback")
        .matching(NSPredicate(format: "label CONTAINS %@", "Published fixture")).firstMatch
    XCTAssertFalse(pending.exists)
    XCTAssertTrue(reveal(acceptedName, in: app, above: true).label.contains("Published fixture"))

    let draftName = app.textFields["profile-name"]
    revealEditable(draftName, in: app, above: true)
    draftName.tap()
    typeSlowly(" edited", into: draftName)
    XCTAssertEqual(draftName.value as? String, "Published fixture edited")
    let month = app.textFields["profile-birth-month"]
    revealEditable(month, in: app, above: true)
    guard ready(month) else { return }
    month.tap()
    month.typeText("\n")
    waitForProfileKeyboardDismissal(app)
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
