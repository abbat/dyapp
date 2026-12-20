import XCTest

#if IOS_UI_FIXTURES
    @MainActor
    final class PeopleSettingsUITests: XCTestCase {
        override func setUp() {
            super.setUp()
            continueAfterFailure = false
        }

        func testContactListsRetainRowsOnFailureAndStayWithTheirOwner() {
            let app = unlockedApp()
            app.launchArguments += ["--ui-test-contact-lists", "-AppleLanguages", "(en)"]
            app.launch()
            defer { app.terminate() }
            createIdentityFromLaunchScreen(app)
            let first = shownPeerId(app)
            guard connectPrivacyFixture(app) else { return }

            exerciseBlockedRefresh(in: app)

            reopen(app)
            openList("passed", in: app)
            seed("passed", in: app, last: "@dddddd")
            tap("unpass-1", in: app)
            waitUntilGone(app.staticTexts["@cccccc"])
            XCTAssertTrue(app.staticTexts["@dddddd"].exists)

            reopen(app)
            openAccount(app)
            tap("settings-create", in: app)
            waitForIdentity(app, where: NSPredicate(format: "label != %@", first))
            let second = shownPeerId(app)
            guard connectPrivacyFixture(app) else { return }
            assertEmpty("blocked", in: app)
            seed("blocked", in: app, last: "@bbbbbb")
            tap("unblock-1", in: app)
            waitUntilGone(app.staticTexts["@aaaaaa"])
            tap("unblock-1", in: app)
            XCTAssertTrue(app.staticTexts["blocked-none"].waitForExistence(timeout: 10))
            reopen(app)
            assertEmpty("passed", in: app)
            seed("passed", in: app, last: "@dddddd")
            tap("unpass-1", in: app)
            waitUntilGone(app.staticTexts["@cccccc"])
            tap("unpass-1", in: app)
            XCTAssertTrue(app.staticTexts["passed-none"].waitForExistence(timeout: 10))

            reopen(app)
            selectIdentity(first, in: app)
            openList("blocked", in: app)
            XCTAssertTrue(app.staticTexts["@bbbbbb"].waitForExistence(timeout: 10))
            XCTAssertFalse(app.staticTexts["@aaaaaa"].exists)
            tap("unblock-1", in: app)
            XCTAssertTrue(app.staticTexts["blocked-none"].waitForExistence(timeout: 10))

            reopen(app)
            openList("passed", in: app)
            XCTAssertTrue(app.staticTexts["@dddddd"].waitForExistence(timeout: 10))
            XCTAssertFalse(app.staticTexts["@cccccc"].exists)
            tap("unpass-1", in: app)
            XCTAssertTrue(app.staticTexts["passed-none"].waitForExistence(timeout: 10))

            reopen(app)
            selectIdentity(second, in: app)
            assertEmpty("passed", in: app)
        }

        private func exerciseBlockedRefresh(in app: XCUIApplication) {
            openList("blocked", in: app)
            seed("blocked", in: app, last: "@bbbbbb")
            tap("blocked-refresh", in: app)
            XCTAssertTrue(app.staticTexts["blocked-error"].waitForExistence(timeout: 10))
            XCTAssertTrue(app.staticTexts["@bbbbbb"].exists)
            tap("blocked-refresh", in: app)
            waitUntilGone(app.staticTexts["blocked-error"])
            tap("unblock-1", in: app)
            waitUntilGone(app.staticTexts["@aaaaaa"])
            XCTAssertTrue(app.staticTexts["@bbbbbb"].exists)
        }

        private func tap(_ id: String, in app: XCUIApplication) {
            let button = reveal(app.buttons[id], in: app, fullyVisible: true)
            guard ready(button) else { return }
            button.tap()
        }

        private func seed(_ list: String, in app: XCUIApplication, last: String) {
            tap("\(list)-fixture-seed", in: app)
            let row = reveal(app.staticTexts[last], in: app, fullyVisible: true)
            XCTAssertTrue(row.waitForExistence(timeout: 30))
        }

        private func openList(_ list: String, in app: XCUIApplication) {
            openSettingsCategory("settings-open", in: app)
            openSettingsCategory("settings-privacy", in: app)
            openSettingsCategory("settings-\(list)", in: app)
        }

        private func assertEmpty(_ list: String, in app: XCUIApplication) {
            openList(list, in: app)
            XCTAssertTrue(app.staticTexts["\(list)-none"].waitForExistence(timeout: 10))
        }

        private func reopen(_ app: XCUIApplication) {
            app.terminate()
            XCTAssertTrue(app.wait(for: .notRunning, timeout: 10))
            app.launch()
            _ = shownPeerId(app)
        }

        private func openAccount(_ app: XCUIApplication) {
            openSettingsCategory("settings-open", in: app)
            openAccountIdentities(in: app)
        }

        private func selectIdentity(_ peer: String, in app: XCUIApplication) {
            openAccount(app)
            let inactive = app.buttons.matching(
                NSPredicate(format: "identifier BEGINSWITH %@", "settings-select-"))
            XCTAssertEqual(inactive.count, 1)
            let button = reveal(inactive.firstMatch, in: app, fullyVisible: true)
            guard ready(button) else { return }
            button.tap()
            waitForIdentity(app, where: NSPredicate(format: "label == %@", peer))
        }

        private func waitForIdentity(_ app: XCUIApplication, where predicate: NSPredicate) {
            let change = XCTNSPredicateExpectation(
                predicate: predicate, object: app.staticTexts["peer-id"])
            XCTAssertEqual(XCTWaiter.wait(for: [change], timeout: 30), .completed)
        }

        private func waitUntilGone(_ element: XCUIElement) {
            let gone = XCTNSPredicateExpectation(
                predicate: NSPredicate(format: "exists == false"), object: element)
            XCTAssertEqual(XCTWaiter.wait(for: [gone], timeout: 15), .completed)
        }
    }
#endif
