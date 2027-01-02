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

        let results = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'result-'"))
        let avatars = results.descendants(matching: .any).matching(identifier: "avatar-photo")
        XCTAssertTrue(avatars.firstMatch.waitForExistence(timeout: 30), app.debugDescription)
        XCTAssertEqual(avatars.count, 1, app.debugDescription)
        var photoRow: XCUIElement?
        var emptyRow: XCUIElement?
        for index in 0..<results.count {
            let row = results.element(boundBy: index)
            if row.descendants(matching: .any)["avatar-photo"].exists {
                photoRow = row
            } else {
                emptyRow = row
            }
        }
        XCTAssertNotNil(photoRow, app.debugDescription)
        XCTAssertNotNil(emptyRow, app.debugDescription)
        photoRow?.tap()
        let galleryPhotos = app.descendants(matching: .any).matching(identifier: "avatar-photo")
        XCTAssertTrue(galleryPhotos.firstMatch.waitForExistence(timeout: 30), app.debugDescription)
        reveal(app.buttons["view-back"], in: app).tap()
        XCTAssertTrue(reveal(app.buttons["result-1"], in: app).exists, app.debugDescription)
        app.navigationBars.buttons.element(boundBy: 0).tap()
        openSearch(app)
        XCTAssertTrue(avatars.firstMatch.waitForExistence(timeout: 30), app.debugDescription)
        XCTAssertEqual(avatars.count, 1, app.debugDescription)
        app.terminate()
    }
}
