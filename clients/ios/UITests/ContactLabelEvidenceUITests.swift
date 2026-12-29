import XCTest

extension ChatsUITests {
    func testContactVerificationLabelsInEnglish() {
        checkContactVerificationLabels(language: "en", locale: "en_US", accessibility: false)
    }

    func testContactVerificationLabelsInRussianAtAccessibilitySizeInDarkAppearance() {
        checkContactVerificationLabels(language: "ru", locale: "ru_RU", accessibility: true)
    }

    private func checkContactVerificationLabels(
        language: String, locale: String, accessibility: Bool
    ) {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)", "--ui-test-chat-peer",
            "--ui-test-contact-label-evidence", "-AppleLanguages", "(\(language))", "-AppleLocale",
            locale,
        ]
        if accessibility {
            app.launchArguments.append(contentsOf: [
                "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityM",
                "--ui-test-appearance", "-app.appearance", "dark",
            ])
        }
        launchPublishedOwner(app)
        let chats = app.buttons["chats-open"]
        guard ready(chats, timeout: 60) else { return }
        chats.tap()
        let requests = app.buttons["chats-requests"]
        guard ready(requests) else { return }
        requests.tap()
        let request = app.buttons["request-1"]
        guard ready(request, timeout: 150) else { return }
        request.tap()

        let verified =
            language == "ru"
            ? "\u{41f}\u{440}\u{43e}\u{432}\u{435}\u{440}\u{435}\u{43d}"
            : "Verified"
        let unverified =
            language == "ru"
            ? "\u{41d}\u{435} \u{41f}\u{440}\u{43e}\u{432}\u{435}\u{440}\u{435}\u{43d}"
            : "Not verified"
        let separator = " \u{00B7} "
        let expected = [
            ("contact-verified", "Public Peer\(separator)\(verified)\(separator)@abcdef"),
            ("contact-unverified", "Public Peer\(separator)\(unverified)\(separator)@abcdef"),
            ("contact-local", "Local Peer"),
        ]
        for (identifier, label) in expected {
            let element = app.descendants(matching: .any).matching(identifier: identifier)
                .firstMatch
            reveal(element, in: app, fullyVisible: true, readOnly: true)
            guard ready(element, timeout: 30) else { return }
            XCTAssertEqual(element.label, label)
        }
        attachStickerState(
            "contact-labels-\(language)-\(accessibility ? "accessibility-dark" : "normal")",
            in: app,
            element: app.descendants(matching: .any).matching(identifier: "contact-local")
                .firstMatch)
    }
}
