import XCTest

extension ChatsUITests {
    private func openMatchedChat(_ app: XCUIApplication) -> Bool {
        let like = reveal(app.buttons["view-like"], in: app, fullyVisible: true)
        guard ready(like) else { return false }
        like.tap()

        let match = app.descendants(matching: .any)["view-match"]
        reveal(match, in: app, timeout: 60, above: true, readOnly: true)
        guard match.exists else { return false }
        let message = reveal(app.buttons["view-message-match"], in: app, fullyVisible: true)
        guard ready(message) else { return false }
        message.tap()
        return waitForVerificationDestination(app.buttons["chat-back"], in: app)
    }

    private func waitForVerificationDestination(
        _ marker: XCUIElement, in app: XCUIApplication
    ) -> Bool {
        guard marker.waitForExistence(timeout: 10) else {
            failControl(marker, in: app, "Verification navigation did not reach its destination")
            return false
        }
        return true
    }

    private func openVerificationProfile(_ app: XCUIApplication) -> Bool {
        guard tapVisibleControl(app.buttons["chat-profile"], in: app) else { return false }
        let peer = app.staticTexts["view-peer"]
        return waitForVerificationDestination(peer, in: app)
    }

    func testVerifiedMarkUpdatesChatListAndCanBeRemoved() {
        assertVerificationEvidence(russian: false)
    }

    func testVerifiedMarkUpdatesChatListAndCanBeRemovedInRussian() {
        assertVerificationEvidence(russian: true)
    }

    private func assertVerificationEvidence(russian: Bool) {
        let language = russian ? "ru" : "en"
        let locale = russian ? "ru_RU" : "en_US"
        let app = openLikedPeer(
            network: "--ui-test-unmetered-network",
            extra: [
                "--ui-test-profile-evidence", "-AppleLanguages", "(\(language))",
                "-AppleLocale", locale, "-UIPreferredContentSizeCategoryName",
                "UICTContentSizeCategoryAccessibilityM",
            ], publishedOwnerFixture: true)
        defer { app.terminate() }
        guard openMatchedChat(app), captureComparison(app, russian: russian) else { return }
        let verifiedLabel =
            russian ? "\u{41f}\u{440}\u{43e}\u{432}\u{435}\u{440}\u{435}\u{43d}" : "Verified"
        guard verifyAndCheckChatList(app, label: verifiedLabel, russian: russian) else { return }
        removeMark(app, label: verifiedLabel, russian: russian)
    }

    private func tapVerificationConfirmation(in app: XCUIApplication) -> Bool {
        let confirm = reveal(
            app.buttons["view-confirm"], in: app, fullyVisible: true, readOnly: true)
        return tapVisibleControl(confirm, in: app)
    }

    private func verifyAndCheckChatList(
        _ app: XCUIApplication, label: String, russian: Bool
    ) -> Bool {
        guard openVerificationProfile(app), tapVerificationConfirmation(in: app) else {
            return false
        }
        let verified = app.staticTexts["view-verified"]
        guard verified.waitForExistence(timeout: 60) else {
            XCTFail("The verified mark did not appear")
            return false
        }
        captureVerification("contact-verified", target: verified, app: app, russian: russian)

        reveal(app.buttons["view-back"], in: app, above: true).tap()
        let heading = app.buttons["chat-profile"]
        XCTAssertTrue(heading.waitForExistence(timeout: 10))
        let marked = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "label CONTAINS %@", label), object: heading)
        XCTAssertEqual(XCTWaiter.wait(for: [marked], timeout: 30), .completed)
        reveal(app.buttons["chat-back"], in: app).tap()
        let row = app.buttons["chat-1"]
        XCTAssertTrue(row.waitForExistence(timeout: 10))
        let listed = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "label CONTAINS %@", label), object: row)
        guard XCTWaiter.wait(for: [listed], timeout: 30) == .completed else {
            XCTFail("The chat list did not show the verified mark")
            return false
        }
        row.tap()
        return waitForVerificationDestination(app.buttons["chat-back"], in: app)
    }

    private func removeMark(_ app: XCUIApplication, label: String, russian: Bool) {
        guard openVerificationProfile(app) else { return }
        let remove = app.buttons["view-unverify"]
        reveal(remove, in: app, fullyVisible: true, readOnly: true)
        guard tapVisibleControl(remove, in: app) else { return }
        let status = app.staticTexts["view-verification-status"]
        let removedLabel =
            russian
            ? "\u{41e}\u{442}\u{43c}\u{435}\u{442}\u{43a}\u{430} \u{43e} \u{43f}\u{440}\u{43e}\u{432}\u{435}\u{440}\u{43a}\u{435} \u{441}\u{43d}\u{44f}\u{442}\u{430}."
            : "Verified mark removed."
        let removed = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "exists == true AND label == %@", removedLabel),
            object: status)
        guard XCTWaiter.wait(for: [removed], timeout: 30) == .completed else {
            XCTFail("Removing the verified mark did not complete: \(app.debugDescription)")
            return
        }
        captureVerification("contact-unverified", target: status, app: app, russian: russian)
        reveal(app.buttons["view-back"], in: app, above: true).tap()
        let unmarked = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "exists == true AND NOT (label CONTAINS %@)", label),
            object: app.buttons["chat-profile"])
        XCTAssertEqual(XCTWaiter.wait(for: [unmarked], timeout: 30), .completed)
    }

    private func captureComparison(_ app: XCUIApplication, russian: Bool) -> Bool {
        guard tapVisibleControl(app.buttons["chat-more"], in: app) else { return false }
        let title =
            russian
            ? "\u{421}\u{440}\u{430}\u{432}\u{43d}\u{438}\u{442}\u{44c} \u{43d}\u{43e}\u{43c}\u{435}\u{440} \u{431}\u{435}\u{437}\u{43e}\u{43f}\u{430}\u{441}\u{43d}\u{43e}\u{441}\u{442}\u{438}"
            : "Compare safety number"
        let item = openMenuItem("chat-safety", label: title, in: app)
        guard tapVisibleControl(item, in: app) else { return false }
        let number = app.staticTexts["safety-number"]
        guard number.waitForExistence(timeout: 30) else {
            XCTFail("The safety number did not appear")
            return false
        }
        captureVerification(
            "contact-comparison", target: number, app: app, russian: russian, viewport: app.frame)
        let guidance = app.staticTexts["safety-comparison-guidance"]
        reveal(guidance, in: app, fullyVisible: true, readOnly: true)
        let guidanceState = "contact-comparison-guidance"
        captureVerification(
            guidanceState, target: guidance, app: app, russian: russian, viewport: app.frame)
        let scan = reveal(app.buttons["safety-scan"], in: app, fullyVisible: true)
        let copy = reveal(app.buttons["safety-copy"], in: app, fullyVisible: true)
        XCTAssertTrue(scan.isEnabled)
        XCTAssertTrue(copy.isEnabled)
        guard tapVisibleControl(app.buttons["safety-done"], in: app) else { return false }
        waitGone(number, in: app)
        return true
    }

    private func captureVerification(
        _ state: String, target: XCUIElement, app: XCUIApplication, russian: Bool,
        viewport: CGRect? = nil
    ) {
        if viewport == nil { reveal(target, in: app, fullyVisible: true, readOnly: true) }
        let visible = viewport ?? revealViewport(try? app.snapshot())
        let frame = target.frame
        let textSize = target.value as? String ?? ""
        XCTAssertTrue(revealFits(frame, in: visible))
        XCTAssertEqual(textSize, "accessibility-medium")
        let name = "\(state)-\(russian ? "ru" : "en")"
        let locale = russian ? "ru_RU" : "en_US"
        let geometry = XCTAttachment(
            string:
                "element=\(frame) viewport=\(visible) locale=\(locale) actualTextSize=\(textSize)")
        geometry.name = "\(name)-geometry"
        geometry.lifetime = .keepAlways
        add(geometry)
        let screenshot = XCTAttachment(screenshot: app.screenshot())
        screenshot.name = name
        screenshot.lifetime = .keepAlways
        add(screenshot)
    }

    func testRealDevicePublicationRaisesOneNoticeAndClearsTheMark() {
        assertNewDeviceEvidence(russian: false)
    }

    func testRealDevicePublicationRaisesOneNoticeAndClearsTheMarkInRussian() {
        assertNewDeviceEvidence(russian: true)
    }

    private func assertNewDeviceEvidence(russian: Bool) {
        let language = russian ? "ru" : "en"
        let locale = russian ? "ru_RU" : "en_US"
        let app = openLikedPeer(
            network: "--ui-test-unmetered-network",
            extra: [
                "--ui-test-peer-new-device", "--ui-test-profile-evidence",
                "-AppleLanguages", "(\(language))", "-AppleLocale", locale,
                "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityM",
            ], publishedOwnerFixture: true)
        defer { app.terminate() }
        guard openMatchedChat(app) else { return }
        reveal(app.buttons["chat-profile"], in: app).tap()
        guard tapVerificationConfirmation(in: app) else { return }
        XCTAssertTrue(app.staticTexts["view-verified"].waitForExistence(timeout: 60))
        reveal(app.buttons["view-back"], in: app, above: true).tap()

        let notice = app.staticTexts["chat-new-device-notice"]
        guard notice.waitForExistence(timeout: 150) else {
            XCTFail(
                "The signed device addition did not reach the open chat: \(app.debugDescription)")
            return
        }
        let heading = app.buttons["chat-profile"]
        let verifiedLabel =
            russian ? "\u{41f}\u{440}\u{43e}\u{432}\u{435}\u{440}\u{435}\u{43d}" : "Verified"
        let unmarked = XCTNSPredicateExpectation(
            predicate: NSPredicate(
                format: "exists == true AND NOT (label CONTAINS %@)", verifiedLabel),
            object: heading)
        XCTAssertEqual(XCTWaiter.wait(for: [unmarked], timeout: 30), .completed)

        let acknowledge = app.buttons["chat-new-device-ack"]
        guard ready(acknowledge, stableFrame: true) else { return }
        captureNewDeviceNotice(notice, acknowledge: acknowledge, in: app, russian: russian)
        acknowledge.tap()
        waitGone(notice, in: app)
        reveal(app.buttons["chat-back"], in: app).tap()
        reveal(app.buttons["chat-1"], in: app).tap()
        let silent = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "exists == false"), object: notice)
        XCTAssertEqual(
            XCTWaiter.wait(for: [silent], timeout: 30), .completed,
            "an acknowledged device change reappeared")
    }

    private func captureNewDeviceNotice(
        _ notice: XCUIElement, acknowledge: XCUIElement, in app: XCUIApplication, russian: Bool
    ) {
        let chat = app.descendants(matching: .any)["chat"].firstMatch
        guard chat.exists else {
            failControl(chat, in: app, "Chat container is missing for the fixed device notice")
            return
        }
        // The notice and its action sit above the thread, outside its scroll viewport.
        let visible = chat.frame.intersection(app.frame)
        captureVerification(
            "contact-new-device-notice", target: notice, app: app, russian: russian,
            viewport: visible)
        captureVerification(
            "contact-new-device-ack", target: acknowledge, app: app, russian: russian,
            viewport: visible)
    }
}
