import XCTest

extension SearchUITests {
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
}
