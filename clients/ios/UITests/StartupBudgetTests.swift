import Darwin
import XCTest

@MainActor
final class StartupBudgetTests: XCTestCase {
    private struct Sample: Codable {
        let warmup: Bool
        let previousProcessTerminated: Bool
        let processStartNs: Int64
        let firstFrameObservedNs: Int64
        let renderedReadyNs: Int64
    }

    override func setUp() {
        super.setUp()
        continueAfterFailure = false
    }

    func testColdReleaseLaunchBudget() throws {
        let output = try XCTUnwrap(
            ProcessInfo.processInfo.environment["DYAPP_STARTUP_SAMPLES"])
        let app = XCUIApplication()
        app.launchArguments = ["--app-lock-off"]
        app.launch()
        createIdentityFromLaunchScreen(app)
        connectLocalNode(app)
        XCTAssertTrue(app.staticTexts["app-ready"].waitForExistence(timeout: 30))
        app.terminate()
        XCTAssertTrue(app.wait(for: .notRunning, timeout: 10))

        var samples: [Sample] = []
        for index in 0..<10 {
            app.launch()
            let processStart = try XCTUnwrap(processStartNs(app.pid))
            let firstFrameObserved = realtimeNs()
            XCTAssertTrue(app.staticTexts["app-ready"].waitForExistence(timeout: 30))
            samples.append(
                Sample(
                    warmup: index == 0,
                    previousProcessTerminated: true,
                    processStartNs: processStart,
                    firstFrameObservedNs: firstFrameObserved,
                    renderedReadyNs: realtimeNs()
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

    private func realtimeNs() -> Int64 {
        Int64(Date().timeIntervalSince1970 * 1_000_000_000)
    }

    private func processStartNs(_ pid: pid_t) -> Int64? {
        var info = proc_bsdinfo()
        let expected = Int32(MemoryLayout<proc_bsdinfo>.size)
        guard proc_pidinfo(pid, PROC_PIDTBSDINFO, 0, &info, expected) == expected else {
            return nil
        }
        return Int64(info.pbi_start_tvsec) * 1_000_000_000
            + Int64(info.pbi_start_tvusec) * 1_000
    }
}
