import XCTest

@MainActor
final class StartupBudgetTests: XCTestCase {
    private struct Sample: Codable {
        let warmup: Bool
        let previousProcessTerminated: Bool
        let processStartNs: UInt64
        let firstFrameObservedNs: UInt64
        let renderedReadyNs: UInt64
    }

    override func setUp() {
        super.setUp()
        continueAfterFailure = false
    }

    func testColdReleaseLaunchBudget() throws {
        let output = try XCTUnwrap(
            ProcessInfo.processInfo.environment["DYAPP_STARTUP_SAMPLES"])
        let app = XCUIApplication()
        app.launchArguments = ["--app-lock-off", "--startup-measurement"]
        app.launch()
        createIdentityFromLaunchScreen(app)
        connectLocalNode(app)
        XCTAssertTrue(app.staticTexts["app-ready"].waitForExistence(timeout: 30))
        app.terminate()
        XCTAssertTrue(app.wait(for: .notRunning, timeout: 10))

        var samples: [Sample] = []
        for index in 0..<10 {
            app.launch()
            let firstFrameObserved = wallNs()
            XCTAssertTrue(app.staticTexts["app-ready"].waitForExistence(timeout: 30))
            let processStart = try XCTUnwrap(processStartNs(app))
            samples.append(
                Sample(
                    warmup: index == 0,
                    previousProcessTerminated: true,
                    processStartNs: processStart,
                    firstFrameObservedNs: firstFrameObserved,
                    renderedReadyNs: wallNs()
                )
            )
            app.terminate()
            XCTAssertTrue(app.wait(for: .notRunning, timeout: 10))
        }
        let encoder = JSONEncoder()
        encoder.keyEncodingStrategy = .convertToSnakeCase
        try encoder.encode(samples).write(
            to: URL(fileURLWithPath: output), options: .atomic)
    }

    private func wallNs() -> UInt64 {
        UInt64(Date().timeIntervalSince1970 * 1_000_000_000)
    }

    private func processStartNs(_ app: XCUIApplication) -> UInt64? {
        UInt64(app.staticTexts["startup-process-start-ns"].label)
    }
}
