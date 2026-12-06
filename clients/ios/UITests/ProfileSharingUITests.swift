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
        network: String, peerPresence: Bool = false, extra: [String] = []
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
        app.launch()
        createIdentity(app)
        connectLocalNode(app)
        publishProfile(app)
        app.navigationBars.buttons.element(boundBy: 0).tap()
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
        XCUIDevice.shared.press(.home)
        XCTAssertTrue(app.wait(for: .runningBackground, timeout: 15))
        app.activate()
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
        let policy = openPhotoDownloadPolicy(app)
        guard ready(policy) else { return }
        let retention = app.staticTexts.matching(
            NSPredicate(format: "label CONTAINS %@", "usually keep originals for 7 days")
        ).firstMatch
        reveal(retention, in: app, fullyVisible: true)
        XCTAssertTrue(retention.exists)
        reveal(policy, in: app, above: true, fullyVisible: true)
        policy.tap()
        let choice = app.buttons["photo-policy-on-tap"].firstMatch
        let onTap = reveal(choice, in: app, fullyVisible: true)
        guard ready(onTap) else { return }
        onTap.tap()
        waitGone(choice, in: app)
        app.terminate()
        XCTAssertTrue(app.wait(for: .notRunning, timeout: 10))
        app.launch()
        waitForOnTapPhotoPolicy(openPhotoDownloadPolicy(app))
    }

    private func openPhotoDownloadPolicy(_ app: XCUIApplication) -> XCUIElement {
        openActiveIdentitySettings(app)
        openSettingsCategory("settings-photos", in: app)
        return revealPhotoDownloadPolicy(in: app)
    }

    private func revealPhotoDownloadPolicy(in app: XCUIApplication) -> XCUIElement {
        let picker = app.buttons["photo-download-policy"].firstMatch
        let photoSection = app.descendants(matching: .any)["photo-download-section"].firstMatch
        reveal(photoSection, in: app, fullyVisible: true, readOnly: true)
        return reveal(picker, in: app, fullyVisible: true)
    }

    private func waitForOnTapPhotoPolicy(_ policy: XCUIElement) {
        let saved = XCTNSPredicateExpectation(
            predicate: NSPredicate(
                format: "enabled == true AND (value == %@ OR label CONTAINS %@)",
                "Only when I ask", "Only when I ask"),
            object: policy)
        XCTAssertEqual(
            XCTWaiter.wait(for: [saved], timeout: 30), .completed, policy.debugDescription)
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
        attachReceivedViewState("\(language)-history", app: app, element: row)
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
        attachReceivedViewState("\(language)-profile", app: app, element: profile)
    }

    private func attachReceivedViewState(
        _ state: String, app: XCUIApplication, element: XCUIElement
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
            string: "element=\(frame) viewport=\(viewport) actualTextSize=\(textSize ?? "unknown")")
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
        captureEmptyShare(app, language: language, configuration: configuration)
        XCTAssertTrue(cards.firstMatch.waitForExistence(timeout: 30))
        reveal(cards.firstMatch, in: app, fullyVisible: true).tap()
        XCTAssertTrue(app.buttons["view-back"].waitForExistence(timeout: 30), app.debugDescription)
        let share = reveal(app.buttons["view-share"], in: app)
        share.tap()
        let target = reveal(app.buttons["share-1"], in: app, fullyVisible: true)
        guard ready(target) else { return }
        attachShareState(
            "\(language)-eligible-target", app: app, element: target, configuration: configuration)
        target.tap()
        #if DEBUG && IOS_UI_FIXTURES
            captureShareRejection(app, language: language, configuration: configuration)
            reveal(target, in: app, fullyVisible: true)
            guard ready(target) else { return }
            target.tap()
        #endif
        let sent = app.staticTexts.matching(identifier: "view-status").matching(
            NSPredicate(format: "label == %@", sentLabel)
        ).firstMatch
        XCTAssertTrue(sent.waitForExistence(timeout: 60), "Share confirmation did not arrive")
        reveal(sent, in: app, above: true, fullyVisible: true)
        attachShareState("\(language)-sent", app: app, element: sent, configuration: configuration)
        reveal(app.buttons["view-back"], in: app, above: true).tap()
        XCTAssertTrue(cards.element(boundBy: 1).waitForExistence(timeout: 30), app.debugDescription)
        XCTAssertTrue(
            shownText("Shared profile received", in: app).waitForExistence(timeout: 150),
            "The distinct peer must receive the exact owner link once")
    }

    private func captureEmptyShare(
        _ app: XCUIApplication, language: String, configuration: [String]
    ) {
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
            "\(language)-empty", app: app, element: empty, configuration: configuration)
        reveal(app.buttons["view-back"], in: app, above: true).tap()
    }

    #if DEBUG && IOS_UI_FIXTURES
        private func captureShareRejection(
            _ app: XCUIApplication, language: String, configuration: [String]
        ) {
            // The test gesture can change the accessibility element type.
            let status = app.descendants(matching: .any)["view-status"]
            XCTAssertTrue(status.waitForExistence(timeout: 30), "Sending status did not appear")
            reveal(status, in: app, above: true, fullyVisible: true)
            attachShareState(
                "\(language)-sending", app: app, element: status, configuration: configuration)
            status.tap()
            let russian =
                "\u{421}\u{43E}\u{43E}\u{431}\u{449}\u{435}"
                + "\u{43D}\u{438}\u{435} \u{43D}\u{435} "
                + "\u{43E}\u{442}\u{43F}\u{440}\u{430}\u{432}\u{43B}\u{435}\u{43D}\u{43E}."
            let label = language == "ru" ? russian : "Message was not sent."
            let failed = app.staticTexts.matching(identifier: "view-status").matching(
                NSPredicate(format: "label == %@", label)
            ).firstMatch
            XCTAssertTrue(failed.waitForExistence(timeout: 30))
            reveal(failed, in: app, fullyVisible: true)
            attachShareState(
                "\(language)-failed", app: app, element: failed, configuration: configuration)
        }
    #endif

    private func attachShareState(
        _ state: String, app: XCUIApplication, element: XCUIElement, configuration: [String]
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
        let requested = configuration.joined(separator: " ")
        let receipt = "element=\(frame) viewport=\(viewport) requested: \(requested)"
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
        let label = privacy.staticTexts[title].firstMatch
        guard label.waitForExistence(timeout: 10) else {
            XCTFail("Privacy row did not expose its label: \(app.debugDescription)")
            return false
        }
        let frame = label.frame
        let origin = app.frame.origin
        app.coordinate(withNormalizedOffset: .zero).withOffset(
            CGVector(dx: frame.minX + frame.height / 2 - origin.x, dy: frame.midY - origin.y)
        ).tap()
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
