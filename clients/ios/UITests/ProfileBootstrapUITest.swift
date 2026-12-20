import XCTest

extension ProfileUITests {
    func connectLocalNode(_ app: XCUIApplication) -> Bool {
        guard loopbackTransition(.editor, { openNetwork(app) }),
            enterBootstrapRows("127.0.0.1:33445", in: app)
        else {
            return false
        }
        let check = reveal(app.buttons["network-check"], in: app, fullyVisible: true)
        let statuses = app.staticTexts.matching(identifier: "network-check-status")
        let readyLabel = "Check the saved or edited addresses before continuing."
        let idle = statuses.matching(NSPredicate(format: "label == %@", readyLabel)).firstMatch
        guard idle.waitForExistence(timeout: 10) else {
            failControl(statuses.firstMatch, in: app, "Bootstrap check was not ready")
            return false
        }
        guard tapVisibleControl(check, in: app) else { return false }

        let admitted = statuses.matching(NSPredicate(format: "label != %@", readyLabel)).firstMatch
        guard admitted.waitForExistence(timeout: 10) else {
            failControl(check, in: app, "Bootstrap check did not start")
            return false
        }
        let answered = statuses.matching(
            NSPredicate(format: "label CONTAINS %@", "compatible node answered")
        ).firstMatch
        guard answered.waitForExistence(timeout: 30) else {
            failControl(
                statuses.firstMatch, in: app, "Bootstrap check did not report a compatible node")
            return false
        }
        guard app.keyboards.firstMatch.waitForNonExistence(timeout: 15) else {
            failControl(check, in: app, "Bootstrap keyboard did not dismiss")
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
