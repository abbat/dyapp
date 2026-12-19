import XCTest

/// The keyboard can keep About focused while the virtual age row scrolls past the viewport.
@MainActor
func revealSeekingAge(_ field: XCUIElement, in app: XCUIApplication) {
    let publication = app.staticTexts["profile-publish-eligibility"]
    let save = app.buttons["profile-save"]
    let genders = app.switches["profile-seeking-gender-1"]
    var above = false
    var visited = Set<String>()
    while !field.exists {
        let screen = try? app.snapshot()
        let visible = revealViewport(screen)
        let anchors = revealAnchors(screen, visible: visible)
        if [publication, save].contains(where: { $0.exists && $0.frame.intersects(visible) }) {
            above = true
        } else if genders.exists && genders.frame.intersects(visible) {
            above = false
        }
        let state = seekingAgeViewport(anchors, above: above)
        guard visited.insert(state).inserted,
            let drag = revealDrag(
                anchors: anchors.map(\.frame), visible: visible, target: nil, above: above)
        else {
            return failControl(field, in: app, "Seeking age has no new visible scroll anchor")
        }
        dragTowardSeekingAge(drag, in: app)
        let progressed = NSPredicate { _, _ in
            if field.exists { return true }
            guard let screen = try? app.snapshot() else { return false }
            let next = revealAnchors(screen, visible: revealViewport(screen))
            return !next.isEmpty && seekingAgeViewport(next, above: above) != state
        }
        let completion = XCTNSPredicateExpectation(predicate: progressed, object: nil)
        guard XCTWaiter.wait(for: [completion], timeout: 30) == .completed else {
            return failControl(
                field, in: app, "Profile form stopped moving before seeking age appeared")
        }
    }
    revealEditable(field, in: app, above: above)
}

private func seekingAgeViewport(_ anchors: [RevealAnchor], above: Bool) -> String {
    "\(above)|" + anchors.map { "\($0.identity)@\($0.frame)" }.joined(separator: "|")
}

@MainActor
private func dragTowardSeekingAge(_ drag: RevealDrag, in app: XCUIApplication) {
    let origin = app.coordinate(withNormalizedOffset: .zero)
    let frame = app.frame
    let start = origin.withOffset(
        CGVector(dx: drag.start.x - frame.minX, dy: drag.start.y - frame.minY))
    // Use half the measured travel so the next snapshot can observe intermediate rows.
    let end = start.withOffset(CGVector(dx: 0, dy: (drag.end.y - drag.start.y) / 2))
    start.press(forDuration: 0, thenDragTo: end, withVelocity: .slow, thenHoldForDuration: 0)
}
