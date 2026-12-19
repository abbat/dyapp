import XCTest

extension ChatsUITests {
    #if DEBUG && IOS_UI_FIXTURES
        func testUnmeteredProfilePhotoLoadsWithoutRequest() {
            let app = openLikedPeer(network: "--ui-test-unmetered-network")
            let photo = reveal(app.descendants(matching: .any)["view-photo"], in: app)
            waitForOriginalPhoto(photo)
            XCTAssertFalse(app.buttons["view-photo-load"].exists)
        }

        func testProfilePhotoReevaluatesAfterNetworkCostChange() {
            let app = openLikedPeer(network: "--ui-test-photo-network-transition")
            let load = reveal(app.buttons["view-photo-load"], in: app)
            guard ready(load) else { return }
            let photo = reveal(app.descendants(matching: .any)["view-photo"], in: app, above: true)
            XCTAssertNotEqual(photo.value as? String, "original-loaded")
            photo.tap()
            waitForOriginalPhoto(photo)
            XCTAssertFalse(load.exists)
        }
    #endif

    func openLikedPeer(
        network: String, peerPresence: Bool = false, extra: [String] = [],
        publishedOwnerFixture: Bool = false
    ) -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments =
            [
                "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
                "--ui-test-chat-peer-likes", network,
            ] + extra
        if peerPresence {
            app.launchArguments += ["--ui-test-peer-presence", "-AppleLanguages", "(en)"]
        }
        if publishedOwnerFixture {
            launchPublishedOwner(app)
        } else {
            app.launch()
            createIdentity(app)
            connectLocalNode(app)
            publishProfile(app)
            app.navigationBars.buttons.element(boundBy: 0).tap()
        }
        reveal(app.buttons["chats-open"], in: app, timeout: 30).tap()

        let liked = app.buttons["chats-liked"]
        XCTAssertTrue(liked.waitForExistence(timeout: 10), app.debugDescription)
        liked.tap()
        let row = app.buttons["liked-1"]
        XCTAssertTrue(row.waitForExistence(timeout: 150), app.debugDescription)
        row.tap()

        XCTAssertTrue(app.buttons["view-back"].waitForExistence(timeout: 30), app.debugDescription)
        return app
    }

    func assertForegroundPresenceDelivered(_ app: XCUIApplication) {
        let acknowledgement = shownText("Foreground presence received", in: app)
        XCTAssertFalse(acknowledgement.exists, "Matching alone must not announce activity")
        let systemSettings = XCUIApplication(bundleIdentifier: "com.apple.Preferences")
        systemSettings.activate()
        guard systemSettings.wait(for: .runningForeground, timeout: 15) else {
            XCTFail("Expected System Settings to take the foreground, got \(systemSettings.state)")
            return
        }
        let backgrounded = NSPredicate { _, _ in
            let state = app.state
            return state == .runningBackground || state == .runningBackgroundSuspended
        }
        let transition = XCTNSPredicateExpectation(predicate: backgrounded, object: nil)
        let result = XCTWaiter.wait(for: [transition], timeout: 15)
        XCTAssertEqual(result, .completed, "Expected background state, got \(app.state)")
        guard result == .completed else { return }
        app.activate()
        guard app.wait(for: .runningForeground, timeout: 15) else {
            XCTFail("Expected DYApp to return to the foreground, got \(app.state)")
            return
        }
        XCTAssertTrue(acknowledgement.waitForExistence(timeout: 60), app.debugDescription)
    }

    func waitForOriginalPhoto(_ photo: XCUIElement) {
        #if DEBUG && IOS_UI_FIXTURES
            let original = XCTNSPredicateExpectation(
                predicate: NSPredicate(format: "value == %@", "original-loaded"), object: photo)
            XCTAssertEqual(XCTWaiter.wait(for: [original], timeout: 30), .completed)
        #endif
    }

    func testPhotoDownloadPolicySurvivesRelaunch() {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
            "-AppleLanguages", "(en)", "--ui-test-metered-network",
        ]
        app.launch()
        createIdentity(app)
        connectLocalNode(app)
        app.navigationBars.buttons.firstMatch.tap()
        openPhotoDownloadPolicy(app)
        let retention = app.staticTexts.matching(
            NSPredicate(format: "label CONTAINS %@", "usually keep originals for 7 days")
        ).firstMatch
        reveal(retention, in: app, fullyVisible: true)
        XCTAssertTrue(retention.exists)
        let onTap = reveal(
            app.buttons["photo-policy-on-tap"], in: app, above: true, fullyVisible: true)
        guard ready(onTap) else { return }
        onTap.tap()
        guard waitForOnTapPhotoPolicy(onTap) else { return }
        app.terminate()
        XCTAssertTrue(app.wait(for: .notRunning, timeout: 10))
        app.launch()
        openPhotoDownloadPolicy(app)
        let reopened = reveal(app.buttons["photo-policy-on-tap"], in: app, fullyVisible: true)
        _ = waitForOnTapPhotoPolicy(reopened)
    }

    private func openPhotoDownloadPolicy(_ app: XCUIApplication) {
        openActiveIdentitySettings(app)
        openSettingsCategory("settings-photos", in: app)
    }

    private func waitForOnTapPhotoPolicy(_ policy: XCUIElement) -> Bool {
        let saved = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "enabled == true AND selected == true"), object: policy)
        let result = XCTWaiter.wait(for: [saved], timeout: 30)
        XCTAssertEqual(result, .completed, policy.debugDescription)
        return result == .completed
    }

    func testReceivedViewFromDistinctPeerInRussian() {
        assertReceivedView(language: "ru", locale: "ru_RU")
    }

    func assertReceivedView(language: String, locale: String) {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
            "--ui-test-chat-peer-views",
            "-AppleLanguages", "(\(language))", "-AppleLocale", locale,
            "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityM",
        ]
        launchPublishedOwner(app)
        openActiveIdentitySettings(app)
        let russianPrivacy =
            "\u{41F}\u{440}\u{438}\u{432}\u{430}\u{442}\u{43D}\u{43E}\u{441}\u{442}\u{44C}"
        let privacyTitle = language == "ru" ? russianPrivacy : "Privacy"
        guard openPrivacySettings(app, title: privacyTitle) else { return }
        let preference = reveal(app.switches["send-profile-views"], in: app, readOnly: true)
        let disabled = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "enabled == true AND value == %@", "0"),
            object: preference)
        XCTAssertEqual(
            XCTWaiter.wait(for: [disabled], timeout: 30), .completed, app.debugDescription)
        assertReceivedViewHistory(app, language: language, locale: locale)
    }

    private func assertReceivedViewHistory(
        _ app: XCUIApplication, language: String, locale: String
    ) {
        let receivedViews = reveal(
            app.buttons["settings-received-views"], in: app, fullyVisible: true)
        guard ready(receivedViews) else { return }
        receivedViews.tap()
        let row = app.buttons.matching(
            NSPredicate(format: "identifier BEGINSWITH %@", "received-view-")
        ).firstMatch
        // The first incoming row is absent until the remote event is received and loaded.
        guard row.waitForExistence(timeout: 150) else {
            attachReceivedViewFailure(app)
            XCTFail("No incoming profile view appeared")
            return
        }
        let identifier = row.identifier
        guard ready(row, timeout: 30) else {
            attachReceivedViewFailure(app)
            return
        }
        let peer = String(identifier.dropFirst("received-view-".count))
        XCTAssertEqual(
            app.buttons["received-views-close"].label,
            language == "ru" ? "\u{417}\u{430}\u{43A}\u{440}\u{44B}\u{442}\u{44C}" : "Close")
        attachReceivedViewState("\(language)-history", app: app, element: row, locale: locale)
        row.tap()
        let profilePeer = app.descendants(matching: .any)["view-peer"].firstMatch
        guard profilePeer.waitForExistence(timeout: 30) else {
            attachReceivedViewFailure(app)
            XCTFail("The received profile row did not open its details")
            return
        }
        let profile = reveal(profilePeer, in: app, above: true, fullyVisible: true)
        XCTAssertFalse(peer.isEmpty)
        XCTAssertEqual(profile.label, "Peer ID: \(peer)")
        attachReceivedViewState("\(language)-profile", app: app, element: profile, locale: locale)
        let back = reveal(app.buttons["view-back"], in: app, above: true, fullyVisible: true)
        guard ready(back) else { return }
        XCTAssertEqual(
            back.label, language == "ru" ? "\u{41D}\u{430}\u{437}\u{430}\u{434}" : "Back")
        back.tap()
        XCTAssertTrue(row.waitForExistence(timeout: 30))
    }

    private func attachReceivedViewState(
        _ state: String, app: XCUIApplication, element: XCUIElement, locale: String
    ) {
        let viewport = revealViewport(try? app.snapshot())
        let frame = element.frame
        XCTAssertTrue(!frame.isEmpty && viewport.contains(frame))
        let name = "incoming-profile-view-\(state)"
        let textSize = element.value as? String
        XCTAssertEqual(textSize, "accessibility-medium")
        let screenshot = XCTAttachment(screenshot: app.screenshot())
        screenshot.name = name
        screenshot.lifetime = .keepAlways
        add(screenshot)
        let geometry = XCTAttachment(
            string: "element=\(frame) viewport=\(viewport) locale=\(locale) "
                + "actualTextSize=\(textSize ?? "unknown")")
        geometry.name = "\(name)-geometry"
        geometry.lifetime = .keepAlways
        add(geometry)
    }

    private func attachReceivedViewFailure(_ app: XCUIApplication) {
        let evidence = XCTAttachment(screenshot: app.screenshot())
        evidence.name = "Incoming profile view failure"
        evidence.lifetime = .keepAlways
        add(evidence)
        let hierarchy = XCTAttachment(string: app.debugDescription)
        hierarchy.name = "Incoming profile view accessibility hierarchy"
        hierarchy.lifetime = .keepAlways
        add(hierarchy)
    }

    func assertProfileShare(language: String, locale: String, sentLabel: String) {
        let app = XCUIApplication()
        let configuration = [
            "-AppleLanguages", "(\(language))", "-AppleLocale", locale,
            "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityM",
        ]
        app.launchArguments =
            [
                "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)",
                "--ui-test-chat-peer-shares",
            ] + configuration
        #if DEBUG && IOS_UI_FIXTURES
            app.launchArguments.append("--ui-test-share-rejection")
        #endif
        launchPublishedOwner(app)
        let chats = app.buttons["chats-open"]
        guard ready(chats, timeout: 60) else { return }
        chats.tap()
        replyToTheRequest(app)

        let cards = app.buttons.matching(identifier: "msg-profile")
        XCTAssertTrue(cards.firstMatch.waitForExistence(timeout: 150), app.debugDescription)
        captureEmptyShare(app, language: language, locale: locale)
        XCTAssertTrue(cards.firstMatch.waitForExistence(timeout: 30))
        reveal(cards.firstMatch, in: app, fullyVisible: true).tap()
        XCTAssertTrue(app.buttons["view-back"].waitForExistence(timeout: 30), app.debugDescription)
        let share = reveal(app.buttons["view-share"], in: app)
        share.tap()
        let target = reveal(app.buttons["share-1"], in: app, fullyVisible: true)
        guard ready(target) else { return }
        attachShareState(
            "\(language)-eligible-target", app: app, element: target, locale: locale)
        target.tap()
        #if DEBUG && IOS_UI_FIXTURES
            captureShareRejection(app, language: language, locale: locale)
            reveal(target, in: app, fullyVisible: true)
            guard ready(target) else { return }
            target.tap()
        #endif
        let sent = app.staticTexts.matching(identifier: "view-status").matching(
            NSPredicate(format: "label == %@", sentLabel)
        ).firstMatch
        XCTAssertTrue(sent.waitForExistence(timeout: 60), "Share confirmation did not arrive")
        reveal(sent, in: app, above: true, fullyVisible: true)
        attachShareState("\(language)-sent", app: app, element: sent, locale: locale)
        reveal(app.buttons["view-back"], in: app, above: true).tap()
        XCTAssertTrue(cards.element(boundBy: 1).waitForExistence(timeout: 30), app.debugDescription)
        XCTAssertTrue(
            shownText("Shared profile received", in: app).waitForExistence(timeout: 150),
            "The distinct peer must receive the exact owner link once")
    }

    private func captureEmptyShare(_ app: XCUIApplication, language: String, locale: String) {
        let profile = app.buttons["chat-profile"]
        guard ready(profile, timeout: 30) else { return }
        profile.tap()
        guard ready(app.buttons["view-back"], timeout: 30) else { return }
        let peerShare = reveal(app.buttons["view-share"], in: app)
        guard ready(peerShare) else { return }
        peerShare.tap()
        let empty = app.staticTexts["view-share-none"]
        XCTAssertTrue(empty.waitForExistence(timeout: 30), "The sole chat belongs to this profile")
        reveal(empty, in: app, fullyVisible: true)
        attachShareState(
            "\(language)-empty", app: app, element: empty, locale: locale)
        reveal(app.buttons["view-back"], in: app, above: true).tap()
    }

    #if DEBUG && IOS_UI_FIXTURES
        private func captureShareRejection(
            _ app: XCUIApplication, language: String, locale: String
        ) {
            let status = app.buttons["view-fixture-reject-share"]
            guard status.waitForExistence(timeout: 30) else {
                XCTFail("Sending fixture did not appear")
                return
            }
            reveal(status, in: app, above: true, fullyVisible: true)
            guard ready(status) else { return }
            attachShareState(
                "\(language)-sending", app: app, element: status, locale: locale)
            status.tap()
            let russian =
                "\u{41D}\u{435} \u{443}\u{434}\u{430}\u{43B}\u{43E}\u{441}\u{44C} "
                + "\u{43E}\u{442}\u{43F}\u{440}\u{430}\u{432}\u{438}\u{442}\u{44C} "
                + "\u{441}\u{43E}\u{43E}\u{431}\u{449}\u{435}\u{43D}\u{438}\u{435}. "
                + "\u{41F}\u{440}\u{43E}\u{432}\u{435}\u{440}\u{44C}\u{442}\u{435} "
                + "\u{43F}\u{43E}\u{434}\u{43A}\u{43B}\u{44E}\u{447}\u{435}\u{43D}\u{438}\u{435} "
                + "\u{438} \u{43F}\u{43E}\u{43F}\u{440}\u{43E}\u{431}\u{443}\u{439}\u{442}\u{435} "
                + "\u{435}\u{449}\u{451} \u{440}\u{430}\u{437}."
            let label =
                language == "ru"
                ? russian
                : "Could not send your message. Check your connection and try again."
            let failed = app.staticTexts.matching(identifier: "view-status").matching(
                NSPredicate(format: "label == %@", label)
            ).firstMatch
            guard failed.waitForExistence(timeout: 30) else {
                XCTFail("Expected localized share failure: \(app.debugDescription)")
                return
            }
            reveal(failed, in: app, fullyVisible: true)
            attachShareState(
                "\(language)-failed", app: app, element: failed, locale: locale)
        }
    #endif

    private func attachShareState(
        _ state: String, app: XCUIApplication, element: XCUIElement, locale: String
    ) {
        XCTAssertTrue(element.exists && element.isHittable)
        let textSize = element.value as? String
        XCTAssertEqual(textSize, "accessibility-medium")
        let frame = element.frame
        let viewport = revealViewport(try? app.snapshot())
        XCTAssertTrue(!frame.isEmpty && viewport.contains(frame))
        let screenshot = XCTAttachment(screenshot: app.screenshot())
        screenshot.name = "ios-profile-share-\(state)"
        screenshot.lifetime = .keepAlways
        add(screenshot)
        let receipt = "element=\(frame) viewport=\(viewport) locale=\(locale)"
        let geometry = XCTAttachment(
            string: "\(receipt) actualTextSize=\(textSize ?? "unknown")")
        geometry.name = "ios-profile-share-\(state)-geometry"
        geometry.lifetime = .keepAlways
        add(geometry)
    }
}


extension ChatsUITests {
    /// Settings holds the receipts switch and the list the block above just filled.
    func toggleReceiptsAndUnblock(_ app: XCUIApplication) {
        app.navigationBars.buttons.element(boundBy: 0).tap()
        openActiveIdentitySettings(app)
        guard openPrivacySettings(app, title: "Privacy") else { return }
        let profileViews = app.switches["send-profile-views"]
        guard ready(profileViews, timeout: 30) else { return }

        let receipts = app.switches["send-read-receipts"].firstMatch
        flip(receipts, in: app)

        openSettingsCategory("settings-blocked", in: app)
        reveal(app.buttons["unblock-1"], in: app).tap()
        XCTAssertTrue(
            app.staticTexts["blocked-none"].waitForExistence(timeout: 30), app.debugDescription)
    }

    private func openPrivacySettings(_ app: XCUIApplication, title: String) -> Bool {
        let privacy = reveal(app.buttons["settings-privacy"], in: app, fullyVisible: true)
        guard ready(privacy) else { return false }
        privacy.tap()
        guard app.navigationBars[title].waitForExistence(timeout: 30) else {
            XCTFail("Privacy settings did not open: \(app.debugDescription)")
            return false
        }
        return true
    }

    private func openActiveIdentitySettings(_ app: XCUIApplication) {
        // Network setup also offers Settings, but its destination has no chat store.
        guard app.staticTexts["app-ready"].waitForExistence(timeout: 60) else {
            return XCTFail("The active identity did not become ready: \(app.debugDescription)")
        }
        let settings = reveal(app.buttons["settings-open"], in: app, fullyVisible: true)
        guard ready(settings) else { return }
        settings.tap()
    }
}
