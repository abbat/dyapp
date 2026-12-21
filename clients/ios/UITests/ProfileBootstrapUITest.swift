import XCTest

extension ProfileUITests {
    func connectLocalNode(_ app: XCUIApplication) -> Bool {
        guard loopbackTransition(.editor, { openNetwork(app) }),
            enterBootstrapRows("127.0.0.1:33445", in: app)
        else {
            return false
        }
        let check = reveal(app.buttons["network-check"], in: app, fullyVisible: true)
        guard tapVisibleControl(check, in: app) else { return false }

        // The following status row can be virtualized while the keyboard is still open.
        guard app.keyboards.firstMatch.waitForNonExistence(timeout: 15) else {
            failControl(check, in: app, "Bootstrap keyboard did not dismiss")
            return false
        }
        let status = reveal(app.staticTexts["network-check-status"], in: app, readOnly: true)
        let answered = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "label CONTAINS %@", "compatible node answered"),
            object: status)
        guard XCTWaiter.wait(for: [answered], timeout: 30) == .completed else {
            failControl(status, in: app, "Bootstrap check did not report a compatible node")
            return false
        }

        let next = app.buttons["network-continue"]
        reveal(next, in: app, fullyVisible: true, readOnly: true)
        guard tapVisibleControl(next, in: app) else { return false }
        guard next.waitForNonExistence(timeout: 15) else {
            failControl(next, in: app, "Bootstrap activation did not close the editor")
            return false
        }
        return true
    }

    private func openNetwork(_ app: XCUIApplication) -> Bool {
        let editor = app.textViews["network-bootstrap"]
        let link = app.buttons["network-edit"]
        let entry = XCTNSPredicateExpectation(
            predicate: NSPredicate { _, _ in editor.exists || link.exists }, object: nil)
        guard XCTWaiter.wait(for: [entry], timeout: 30) == .completed else {
            failControl(link, in: app, "No bootstrap editor or network entry appeared")
            return false
        }
        if !editor.exists {
            guard ready(link, stableFrame: true) else { return false }
            link.tap()
        }
        let loaded = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "exists == true AND enabled == true"), object: editor)
        guard XCTWaiter.wait(for: [loaded], timeout: 10) == .completed else {
            failControl(editor, in: app, "Bootstrap draft did not finish loading")
            return false
        }
        return true
    }
}
