import XCTest

extension ProfileUITests {
    func testTerminationDuringProofResumesTheConfirmedPublication() {
        let app = unlockedApp()
        let base = app.launchArguments
        app.launchArguments = base + ["--ui-test-hold-profile-proof"]
        app.launch()
        createIdentity(app)
        connectLocalNode(app)
        openProfile(app)
        guard saveDraftBeforePublication(app) else { return }
        publish(app)
        let progress = app.descendants(matching: .any)["profile-proof-progress"]
        XCTAssertTrue(reveal(progress, in: app, timeout: 60).exists, app.debugDescription)

        app.terminate()
        app.launchArguments = base
        app.launch()
        openProfile(app)
        let readback = app.descendants(matching: .any).matching(
            identifier: "profile-published-readback")
        XCTAssertTrue(
            reveal(readback.firstMatch, in: app, timeout: 180).exists, app.debugDescription)
        let values = readback.allElementsBoundByIndex.map(\.label)
            .joined(separator: ", ").components(separatedBy: ", ")
        XCTAssertTrue(values.contains("1"), "\(values)")
    }
}
