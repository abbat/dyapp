import XCTest

extension ProfileUITests {
    func testTerminationDuringProofResumesTheConfirmedPublication() {
        let app = unlockedApp()
        let base = app.launchArguments
        app.launchArguments = base + ["--ui-test-hold-profile-proof"]
        app.launch()
        createIdentity(app)
        guard connectLocalNode(app) else { return }
        openProfile(app)
        guard saveDraftBeforePublication(app) else { return }
        publish(app)
        let progress = app.descendants(matching: .any)["profile-proof-progress"]
        XCTAssertTrue(reveal(progress, in: app, timeout: 60).exists, app.debugDescription)

        app.terminate()
        app.launchArguments = base + ["--ui-test-resume-readiness"]
        app.launch()
        openProfile(app)
        let completion = app.staticTexts["profile-publication-resume-readiness"]
        let recovered = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "exists == true AND label == %@", "1"),
            object: completion)
        guard XCTWaiter.wait(for: [recovered], timeout: 180) == .completed else {
            return XCTFail("Publication recovery did not report version 1: \(app.debugDescription)")
        }

        let readback = app.descendants(matching: .any).matching(
            identifier: "profile-published-readback")
        XCTAssertTrue(
            reveal(readback.firstMatch, in: app, timeout: 60, readOnly: true).exists,
            app.debugDescription)
        let values = readback.allElementsBoundByIndex.map(\.label)
            .joined(separator: ", ").components(separatedBy: ", ")
        XCTAssertTrue(values.contains("1"), "\(values)")
    }
}
