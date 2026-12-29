import XCTest

extension ChatsUITests {
    private struct ChatDeliveryLabels {
        let pending: String
        let sent: String
        let delivered: String
        let read: String

        init(russian: Bool) {
            pending =
                russian
                ? "\u{41e}\u{436}\u{438}\u{434}\u{430}\u{435}\u{442} \u{43e}\u{442}\u{43f}\u{440}\u{430}\u{432}\u{43a}\u{438}"
                : "Pending"
            sent =
                russian
                ? "\u{41e}\u{442}\u{43f}\u{440}\u{430}\u{432}\u{43b}\u{435}\u{43d}\u{43e}"
                : "Sent"
            delivered =
                russian
                ? "\u{414}\u{43e}\u{441}\u{442}\u{430}\u{432}\u{43b}\u{435}\u{43d}\u{43e}"
                : "Delivered"
            read =
                russian
                ? "\u{41f}\u{440}\u{43e}\u{447}\u{438}\u{442}\u{430}\u{43d}\u{43e}"
                : "Read"
        }
    }

    func testDeliveryMarkersInEnglish() {
        checkDeliveryMarkers(language: "en", locale: "en_US", contentSize: nil)
    }

    func testDeliveryMarkersInEnglishAtAccessibilityTextSize() {
        checkDeliveryMarkers(
            language: "en", locale: "en_US", contentSize: "UICTContentSizeCategoryAccessibilityM")
    }

    func testDeliveryMarkersInRussian() {
        checkDeliveryMarkers(language: "ru", locale: "ru_RU", contentSize: nil)
    }

    func testDeliveryMarkersInRussianAtAccessibilityTextSize() {
        checkDeliveryMarkers(
            language: "ru", locale: "ru_RU", contentSize: "UICTContentSizeCategoryAccessibilityM")
    }

    private func checkDeliveryMarkers(language: String, locale: String, contentSize: String?) {
        let app = XCUIApplication()
        app.launchArguments = [
            "--app-lock-off", "--ui-test-slot-root=\(UUID().uuidString)", "--ui-test-chat-peer",
            "--ui-test-delivery-evidence", "-AppleLanguages", "(\(language))", "-AppleLocale",
            locale,
        ]
        if let contentSize {
            app.launchArguments.append(contentsOf: [
                "-UIPreferredContentSizeCategoryName", contentSize,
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
        let day = app.staticTexts["chat-day-separator"]
        reveal(day, in: app, fullyVisible: true, readOnly: true)
        guard ready(day, timeout: 30) else { return }
        XCTAssertFalse(day.label.isEmpty)

        let labels = ChatDeliveryLabels(russian: language == "ru")
        let expected = [
            ("pending", labels.pending), ("nodeAccepted", labels.sent),
            ("deviceReceived", labels.delivered), ("read", labels.read),
        ]
        for (state, label) in expected {
            let marker = deliveryMarker(state, in: app)
            reveal(marker, in: app, fullyVisible: true, readOnly: true)
            guard ready(marker, timeout: 30) else { return }
            XCTAssertEqual(marker.label, label)
        }
        attachStickerState(
            "chat-delivery-\(language)-\(contentSize == nil ? "normal" : "accessibility")",
            in: app, element: deliveryMarker("read", in: app))
    }

    private func deliveryMarker(_ state: String, in app: XCUIApplication) -> XCUIElement {
        app.descendants(matching: .any).matching(identifier: "chat-delivery-\(state)").firstMatch
    }
}
