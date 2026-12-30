import XCTest

extension ChatsUITests {
    func testPublishedPhotoAppearsOnChatRowAndHeaderAndEmptyProfileKeepsFallback() {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
            "--ui-test-search-peers", "--ui-test-unmetered-network",
        ]
        launchPublishedOwner(app)
        reveal(app.buttons["chats-open"], in: app, timeout: 30).tap()
        reveal(app.buttons["chats-liked"], in: app).tap()
        XCTAssertTrue(app.buttons["liked-1"].waitForExistence(timeout: 150), app.debugDescription)

        reveal(app.buttons["chats-requests"], in: app).tap()
        let emptyRow = app.buttons["request-1"]
        XCTAssertTrue(emptyRow.waitForExistence(timeout: 30), app.debugDescription)
        XCTAssertFalse(emptyRow.descendants(matching: .any)["avatar-photo"].exists)
        emptyRow.tap()
        XCTAssertTrue(
            app.staticTexts["chat-request-notice"].waitForExistence(timeout: 30),
            app.debugDescription)
        let emptyHeader = app.buttons["chat-profile"]
        XCTAssertFalse(emptyHeader.descendants(matching: .any)["avatar-photo"].exists)
        reveal(app.buttons["chat-back"], in: app).tap()

        reveal(app.buttons["liked-1"], in: app).tap()
        let like = reveal(app.buttons["view-like"], in: app, fullyVisible: true)
        like.tap()
        XCTAssertTrue(
            reveal(app.descendants(matching: .any)["view-match"], in: app, timeout: 60).exists,
            app.debugDescription)
        reveal(app.buttons["view-message-match"], in: app).tap()
        XCTAssertTrue(
            app.textFields["chat-input"].waitForExistence(timeout: 30), app.debugDescription)
        let photoHeader = app.buttons["chat-profile"]
        let headerAvatar = photoHeader.descendants(matching: .any)["avatar-photo"]
        XCTAssertTrue(headerAvatar.waitForExistence(timeout: 30), app.debugDescription)

        reveal(app.buttons["chat-back"], in: app).tap()
        let photoRow = app.buttons["chat-1"]
        XCTAssertTrue(photoRow.waitForExistence(timeout: 30), app.debugDescription)
        let rowAvatar = photoRow.descendants(matching: .any)["avatar-photo"]
        XCTAssertTrue(rowAvatar.waitForExistence(timeout: 30), app.debugDescription)
        app.navigationBars.buttons.element(boundBy: 0).tap()
        reveal(app.buttons["chats-open"], in: app).tap()
        XCTAssertTrue(photoRow.waitForExistence(timeout: 30), app.debugDescription)
        XCTAssertTrue(rowAvatar.waitForExistence(timeout: 30), app.debugDescription)
        photoRow.tap()
        XCTAssertTrue(headerAvatar.waitForExistence(timeout: 30), app.debugDescription)
        reveal(app.buttons["chat-back"], in: app).tap()
        app.terminate()
    }
}
