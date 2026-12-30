import Darwin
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
            let firstFrameObserved = machNs()
            XCTAssertTrue(app.staticTexts["app-ready"].waitForExistence(timeout: 30))
            let processStart = try XCTUnwrap(processStartNs(app))
            samples.append(
                Sample(
                    warmup: index == 0,
                    previousProcessTerminated: true,
                    processStartNs: processStart,
                    firstFrameObservedNs: firstFrameObserved,
                    renderedReadyNs: machNs()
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

    private func machNs() -> UInt64 {
        var timebase = mach_timebase_info_data_t()
        _ = mach_timebase_info(&timebase)
        let scale = Double(timebase.numer) / Double(timebase.denom)
        return UInt64(Double(mach_absolute_time()) * scale)
    }

    private func processStartNs(_ app: XCUIApplication) -> UInt64? {
        let value = app.staticTexts["app-ready"].value as? String
        return value.flatMap(UInt64.init)
    }
}
