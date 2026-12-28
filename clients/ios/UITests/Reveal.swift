import XCTest


@MainActor
func openSettingsCategory(_ id: String, in app: XCUIApplication) {
    let category = reveal(app.buttons[id], in: app)
    guard ready(category) else { return }
    category.tap()
}

@MainActor
func returnToSettingsHub(_ app: XCUIApplication) -> Bool {
    let back = app.buttons["settings-category-back"]
    guard ready(back) else { return false }
    back.tap()
    waitGone(back, in: app)
    return true
}

@MainActor
func openAccountIdentities(in app: XCUIApplication) {
    openSettingsCategory("settings-account", in: app)
    openSettingsCategory("settings-identities", in: app)
}

@MainActor
func assertSettingsCollectionCount(_ id: String, count: Int, in app: XCUIApplication) {
    let row = app.buttons[id]
    let loaded = XCTNSPredicateExpectation(
        predicate: NSPredicate(format: "exists == true AND value == %@", count.formatted()),
        object: row)
    XCTAssertEqual(XCTWaiter.wait(for: [loaded], timeout: 15), .completed, app.debugDescription)
}

/// Virtual rows are revealed with completed native gestures and fresh geometry per step.
@MainActor
@discardableResult
func reveal(
    _ element: XCUIElement, in app: XCUIApplication, timeout: TimeInterval = 30,
    above: Bool = false, fullyVisible: Bool = false, readOnly: Bool = false,
    dragAnchor: XCUIElement? = nil, onVisible: ((any XCUIElementSnapshot) -> Void)? = nil
) -> XCUIElement {
    let row = element.firstMatch
    var deadline = ProcessInfo.processInfo.systemUptime + timeout
    var visited = Set<String>()
    while ProcessInfo.processInfo.systemUptime < deadline {
        let screen = try? app.snapshot()
        let visible = revealViewport(screen)
        let snapshot = row.exists ? (try? row.snapshot()) : nil
        let frame = snapshot?.frame
        let name = snapshot?.identifier ?? "unmaterialized target"
        // Fixed controls such as the chat header sit outside the scrolling viewport.
        if !fullyVisible, !readOnly, let frame, !frame.intersects(visible), row.isHittable {
            return element
        }
        // Hittability may describe only an exposed fragment. Editable controls must also
        // expose their actual tap area above the current keyboard before native entry.
        if let snapshot, let frame, !frame.isEmpty, frame.intersects(visible),
            !fullyVisible || revealFits(frame, in: visible), readOnly || row.isHittable
        {
            onVisible?(snapshot)
            return element
        }
        if !readOnly, let frame, revealFits(frame, in: visible) {
            if row.isEnabled {
                _ = ready(row, timeout: max(0, deadline - ProcessInfo.processInfo.systemUptime))
            }
            return element
        }
        let anchors = revealAnchors(screen, visible: visible)
        let dragFrames = revealDragFrames(
            anchors: anchors, dragAnchor: dragAnchor, visible: visible)
        let state = "\(visible)|\(String(describing: frame))|\(anchors)"
        let drag = revealDrag(
            anchors: dragFrames, visible: visible,
            target: frame.flatMap { revealFits($0, in: visible) || $0.isEmpty ? nil : $0 },
            above: above)
        if visited.insert(state).inserted, let drag {
            performRevealDrag(from: drag.start, to: drag.end, in: app)
        }
        if !visited.contains(revealState(app, row: row))
            || awaitRevealProgress(app, row: row, visited: visited, until: deadline)
        {
            deadline = ProcessInfo.processInfo.systemUptime + timeout
            continue
        }
        deadline = revealRecoveryDeadline(
            RevealRecovery(
                app: app, row: row, visited: visited, deadline: deadline,
                above: above, timeout: timeout))
    }
    failControl(row, in: app, "Reveal deadline exceeded before the target became ready")
    return element
}

@MainActor
private func revealDragFrames(
    anchors: [RevealAnchor], dragAnchor: XCUIElement?, visible: CGRect
) -> [CGRect] {
    if let dragAnchor, let snapshot = try? dragAnchor.snapshot(),
        visible.contains(snapshot.frame)
    {
        return [snapshot.frame]
    }
    return anchors.map(\.frame)
}

@MainActor
private func performRevealDrag(from start: CGPoint, to end: CGPoint, in app: XCUIApplication) {
    let origin = app.coordinate(withNormalizedOffset: .zero)
    let frame = app.frame
    func coordinate(_ point: CGPoint) -> XCUICoordinate {
        origin.withOffset(CGVector(dx: point.x - frame.minX, dy: point.y - frame.minY))
    }
    coordinate(start).press(
        forDuration: 0, thenDragTo: coordinate(end), withVelocity: .slow,
        thenHoldForDuration: 0)
}

@MainActor
struct RevealRecovery {
    let app: XCUIApplication
    let row: XCUIElement
    let visited: Set<String>
    let deadline: TimeInterval
    let above: Bool
    let timeout: TimeInterval
}

@MainActor
private func revealRecoveryDeadline(_ recovery: RevealRecovery) -> TimeInterval {
    // A native collection gesture can materialize a row that the measured drag could not move.
    let app = recovery.app, row = recovery.row
    let screen = try? app.snapshot()
    let visible = revealViewport(screen)
    let snapshot = row.exists ? (try? row.snapshot()) : nil
    let frame = snapshot?.frame
    let down = frame.map { $0.midY < visible.midY } ?? recovery.above
    if down { app.swipeDown() } else { app.swipeUp() }
    guard awaitRevealProgress(app, row: row, visited: recovery.visited, until: recovery.deadline)
    else {
        let name = snapshot?.identifier ?? "unmaterialized target"
        let geometry = "frame=\(String(describing: frame)), viewport=\(visible)"
        failControl(row, in: app, "Form made no scroll progress revealing \(name), \(geometry)")
        return recovery.deadline
    }
    return ProcessInfo.processInfo.systemUptime + recovery.timeout
}

@MainActor
private func awaitRevealProgress(
    _ app: XCUIApplication, row: XCUIElement, visited: Set<String>, until deadline: TimeInterval
) -> Bool {
    let remaining = deadline - ProcessInfo.processInfo.systemUptime
    guard remaining > 0 else { return false }
    // A row that already exists or a viewport we already visited cannot extend the deadline.
    let progressed = NSPredicate { _, _ in
        !visited.contains(revealState(app, row: row))
    }
    let expectation = XCTNSPredicateExpectation(predicate: progressed, object: nil)
    return XCTWaiter.wait(for: [expectation], timeout: remaining) == .completed
}

@MainActor
private func revealState(_ app: XCUIApplication, row: XCUIElement) -> String {
    let screen = try? app.snapshot()
    let visible = revealViewport(screen)
    let frame = row.exists ? (try? row.snapshot())?.frame : nil
    return "\(visible)|\(String(describing: frame))|\(revealAnchors(screen, visible: visible))"
}

@MainActor
func ready(
    _ control: XCUIElement, timeout: TimeInterval = 10, stableFrame: Bool = false
) -> Bool {
    var previousFrame: CGRect?
    let readiness = NSPredicate { _, _ in
        guard control.exists, control.isEnabled, control.isHittable else {
            previousFrame = nil
            return false
        }
        guard stableFrame else { return true }
        let frame = control.frame
        defer { previousFrame = frame }
        return !frame.isEmpty && previousFrame == frame
    }
    let result = XCTWaiter.wait(
        for: [XCTNSPredicateExpectation(predicate: readiness, object: nil)], timeout: timeout)
    if result != .completed {
        let message = "Control not ready: \(control), waiter=\(result)"
        failControl(control, in: XCUIApplication(), message)
    }
    return result == .completed
}

/// Tap SwiftUI controls by stable app-frame geometry; fixed headers are outside the form viewport.
@MainActor
func tapVisibleControl(_ element: XCUIElement, in app: XCUIApplication) -> Bool {
    let control = element.firstMatch
    var previousFrame: CGRect?
    let visible = NSPredicate { _, _ in
        guard let screen = try? app.snapshot(), control.exists,
            let snapshot = try? control.snapshot(), snapshot.isEnabled, !snapshot.frame.isEmpty,
            screen.frame.contains(snapshot.frame)
        else {
            previousFrame = nil
            return false
        }
        defer { previousFrame = snapshot.frame }
        return previousFrame == snapshot.frame
    }
    let expectation = XCTNSPredicateExpectation(predicate: visible, object: nil)
    guard XCTWaiter.wait(for: [expectation], timeout: 10) == .completed,
        let frame = previousFrame
    else {
        failControl(control, in: app, "Control never reached a stable, visible, enabled frame")
        return false
    }
    let origin = app.frame.origin
    app.coordinate(withNormalizedOffset: .zero).withOffset(
        CGVector(dx: frame.midX - origin.x, dy: frame.midY - origin.y)
    ).tap()
    return true
}

/// Reuse one accessibility observation for both control readiness and tap geometry.
@MainActor
func tapVisibleButton(_ identifier: String, in app: XCUIApplication) -> Bool {
    var previousPoint: CGPoint?
    var previousFrame: CGRect?
    let visible = NSPredicate { _, _ in
        guard let screen = try? app.snapshot(),
            let frame = visibleButtonFrame(identifier, in: screen)
        else {
            previousPoint = nil
            previousFrame = nil
            return false
        }
        let point = CGPoint(x: frame.midX - screen.frame.minX, y: frame.midY - screen.frame.minY)
        defer {
            previousPoint = point
            previousFrame = frame
        }
        return previousFrame == frame && previousPoint == point
    }
    let expectation = XCTNSPredicateExpectation(predicate: visible, object: nil)
    guard XCTWaiter.wait(for: [expectation], timeout: 10) == .completed,
        let point = previousPoint
    else {
        failControl(app.buttons[identifier], in: app, "Button never reached a stable enabled frame")
        return false
    }
    app.coordinate(withNormalizedOffset: .zero).withOffset(
        CGVector(dx: point.x, dy: point.y)
    ).tap()
    return true
}

@MainActor
func failControl(
    _ control: XCUIElement, in app: XCUIApplication, _ message: String,
    file: StaticString = #filePath, line: UInt = #line
) {
    XCTContext.runActivity(named: "UI state at control failure") { activity in
        let screenshot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        screenshot.name = "Screen at control failure"
        activity.add(screenshot)
        let hierarchy = XCTAttachment(
            string: "Target: \(control.debugDescription)\n\n\(app.debugDescription)")
        hierarchy.name = "Accessibility hierarchy at control failure"
        activity.add(hierarchy)
    }
    XCTFail(message, file: file, line: line)
}

/// Draft loading, scrolling and focus readiness are independent completed transitions.
@MainActor
@discardableResult
func revealEditable(_ field: XCUIElement, in app: XCUIApplication, above: Bool = false)
    -> XCUIElement
{
    reveal(field, in: app, above: above, fullyVisible: true)
    guard ready(field, timeout: 30) else { return field }
    return reveal(field, in: app, above: above, fullyVisible: true)
}

/// Activate the identified SwiftUI switch once after its native child reaches stable geometry.
@MainActor
private func setSwitch(
    _ toggle: XCUIElement, value: String, in app: XCUIApplication, above: Bool = false
) -> Bool {
    reveal(toggle, in: app, above: above, fullyVisible: true)
    if toggle.value as? String == value { return true }
    let nested = toggle.switches.firstMatch
    let control = nested.exists && !nested.frame.isEmpty ? nested : toggle
    if control == nested {
        reveal(control, in: app, above: above, fullyVisible: true, readOnly: true)
        guard tapVisibleNestedSwitch(control, in: toggle, app: app) else { return false }
    } else {
        guard ready(control, stableFrame: true) else { return false }
        control.tap()
    }
    let result = XCTWaiter.wait(
        for: [
            XCTNSPredicateExpectation(
                predicate: NSPredicate(format: "value == %@", value), object: toggle)
        ], timeout: 10)
    guard result == .completed else {
        failControl(
            control, in: app,
            "Switch \(toggle.identifier) did not reach \(value); "
                + "row=\(String(describing: toggle.value)), "
                + "control=\(String(describing: control.value))"
        )
        return false
    }
    return true
}

@MainActor
private func tapVisibleNestedSwitch(
    _ control: XCUIElement, in toggle: XCUIElement, app: XCUIApplication
) -> Bool {
    let identifier = toggle.identifier
    var previousFrame: CGRect?
    let visible = NSPredicate { _, _ in
        guard let screen = try? app.snapshot(),
            let frame = nestedSwitchFrame(identifier, in: screen),
            revealFits(frame, in: revealViewport(screen))
        else {
            previousFrame = nil
            return false
        }
        let relativeFrame = frame.offsetBy(dx: -screen.frame.minX, dy: -screen.frame.minY)
        defer { previousFrame = relativeFrame }
        return relativeFrame == previousFrame
    }
    let expectation = XCTNSPredicateExpectation(predicate: visible, object: nil)
    guard XCTWaiter.wait(for: [expectation], timeout: 10) == .completed,
        let frame = previousFrame
    else {
        failControl(control, in: app, "Nested switch never reached a stable, visible frame")
        return false
    }
    app.coordinate(withNormalizedOffset: .zero).withOffset(
        CGVector(dx: frame.midX, dy: frame.midY)
    ).tap()
    return true
}

@MainActor
func flip(_ toggle: XCUIElement, in app: XCUIApplication, above: Bool = false) {
    reveal(toggle, in: app, above: above)
    guard ready(toggle), let value = toggle.value as? String, ["0", "1"].contains(value) else {
        XCTFail("Switch has no ready binary state: \(toggle.identifier)")
        return
    }
    _ = setSwitch(toggle, value: value == "0" ? "1" : "0", in: app, above: above)
}

/// Draft save clears consent, so wait for the successful save status before tapping switches.
@MainActor
func saveDraftBeforePublication(_ app: XCUIApplication, above: Bool = false) -> Bool {
    let save = app.buttons["profile-save"]
    reveal(save, in: app, above: above, fullyVisible: true, readOnly: true)
    guard tapVisibleButton("profile-save", in: app) else { return false }
    let status = reveal(app.staticTexts["profile-status"], in: app, readOnly: true)
    let russianSaved =
        "\u{427}\u{435}\u{440}\u{43D}\u{43E}\u{432}\u{438}\u{43A} "
        + "\u{441}\u{43E}\u{445}\u{440}\u{430}\u{43D}\u{451}\u{43D}"
    let saved = XCTNSPredicateExpectation(
        predicate: NSPredicate(
            format: "exists == true AND label IN %@", ["Draft saved", russianSaved]),
        object: status)
    let result = XCTWaiter.wait(for: [saved], timeout: 30)
    XCTAssertEqual(result, .completed, "Draft save did not complete before publication consent")
    return result == .completed
}

/// Confirm the required state, observe each completion, then start proof and publication.
@MainActor
func publish(_ app: XCUIApplication) {
    for id in ["profile-confirm-adult", "profile-confirm-public"] {
        guard setSwitch(app.switches[id], value: "1", in: app) else { return }
    }
    let button = app.buttons["profile-prepare-publish"]
    reveal(button, in: app)
    guard ready(button) else { return }
    button.tap()
}

/// The country row is available when the preview finishes loading the saved draft.
@MainActor
func assertSavedPlacePreview(_ name: String, in app: XCUIApplication) {
    let rows = app.descendants(matching: .any)
    let country = rows["preview-country"].firstMatch
    guard country.waitForExistence(timeout: 30) else {
        return XCTFail("Saved country did not load in the preview: \(app.debugDescription)")
    }
    XCTAssertTrue(country.label.contains("Germany"), country.label)
    let place = rows["preview-place"].firstMatch
    guard place.waitForExistence(timeout: 10) else {
        return XCTFail("Saved place did not load in the preview: \(app.debugDescription)")
    }
    XCTAssertTrue(place.label.contains(name), place.label)
}

/// Per-character native calls await app idleness; fast TextEditor typing can reorder input.
@MainActor
func typeSlowly(_ text: String, into element: XCUIElement) {
    for character in text { element.typeText(String(character)) }
}

@MainActor
func enterPlaceQuery(_ query: String, replacing previous: String, in field: XCUIElement) -> Bool {
    let erase = String(repeating: XCUIKeyboardKey.delete.rawValue, count: previous.count)
    field.typeText(erase + query)
    let entered = XCTNSPredicateExpectation(
        predicate: NSPredicate(format: "value == %@", query), object: field)
    let result = XCTWaiter.wait(for: [entered], timeout: 15)
    XCTAssertEqual(result, .completed, "Place query did not reach \(query): \(field)")
    return result == .completed
}

@MainActor
func selectProfilePlace(_ id: String, field: XCUIElement, in app: XCUIApplication) -> Bool {
    let place = reveal(app.buttons[id], in: app, fullyVisible: true)
    guard ready(place) else { return false }
    let label = place.label
    place.tap()
    let picked = XCTNSPredicateExpectation(
        predicate: NSPredicate(format: "value == %@", label), object: field)
    let result = XCTWaiter.wait(for: [picked], timeout: 15)
    XCTAssertEqual(result, .completed, "Place \(id) was not selected: \(app.debugDescription)")
    return result == .completed
}

@MainActor
func waitForProfileKeyboardDismissal(_ app: XCUIApplication) {
    let dismissed = XCTNSPredicateExpectation(
        predicate: NSPredicate(format: "exists == false"), object: app.keyboards.firstMatch)
    XCTAssertEqual(XCTWaiter.wait(for: [dismissed], timeout: 15), .completed)
}

@MainActor
func dismissKeyboard(_ app: XCUIApplication, button identifier: String) {
    guard app.keyboards.firstMatch.exists else { return }
    let dismiss = app.buttons[identifier]
    guard ready(dismiss, timeout: 15) else { return }
    dismiss.tap()
    waitForProfileKeyboardDismissal(app)
}
