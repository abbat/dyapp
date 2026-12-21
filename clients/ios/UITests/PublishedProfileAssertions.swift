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
    reveal(acceptedName, in: app, above: true, readOnly: true)
    XCTAssertTrue(acceptedName.label.contains("Published fixture"))

    let draftName = app.textFields["profile-name"]
    revealEditable(draftName, in: app, above: true)
    draftName.tap()
    typeSlowly(" edited", into: draftName)
    XCTAssertEqual(draftName.value as? String, "Published fixture edited")
    draftName.typeText("\n")
    waitForProfileKeyboardDismissal(app)
    XCTAssertTrue(reveal(pending, in: app, readOnly: true).exists)

    guard saveDraftBeforePublication(app, above: true) else { return }
    XCTAssertTrue(reveal(pending, in: app, readOnly: true).exists)
    XCTAssertTrue(reveal(acceptedName, in: app, readOnly: true).label.contains("Published fixture"))
    XCTAssertFalse(acceptedName.label.contains(" edited"))
}
