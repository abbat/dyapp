import AppKit
import ApplicationServices
import Foundation

private enum SmokeFailure: Error {
    case exitedBeforeSetup(Int32)
    case accessibilityUnavailable
    case setupTimedOut
    case quitRejected
    case quitTimedOut
    case abnormalExit(Int32)
}

private func attribute(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
    var value: CFTypeRef?
    guard AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success else {
        return nil
    }
    return value
}

private func showsSetup(_ app: AXUIElement, label: String) -> Bool {
    let deadline = ProcessInfo.processInfo.systemUptime + 3
    var pending = attribute(app, kAXWindowsAttribute) as? [AXUIElement] ?? []
    while ProcessInfo.processInfo.systemUptime < deadline, let element = pending.popLast() {
        let role = attribute(element, kAXRoleAttribute) as? String
        let title = attribute(element, kAXTitleAttribute) as? String
        if role == kAXButtonRole && title == label {
            return true
        }
        pending.append(contentsOf: attribute(element, kAXChildrenAttribute) as? [AXUIElement] ?? [])
    }
    return false
}

private func waitUntil(_ timeout: TimeInterval, condition: () -> Bool) -> Bool {
    let deadline = ProcessInfo.processInfo.systemUptime + timeout
    let timer = Timer(timeInterval: 0.1, repeats: true) { _ in }
    RunLoop.current.add(timer, forMode: .default)
    defer { timer.invalidate() }
    while ProcessInfo.processInfo.systemUptime < deadline {
        if condition() { return true }
        _ = RunLoop.current.run(mode: .default, before: Date(timeIntervalSinceNow: 0.1))
    }
    return false
}

private func launchAndQuit(executable: String, label: String) throws {
    let process = Process()
    process.executableURL = URL(fileURLWithPath: executable)
    process.arguments = ["-AppleLanguages", "(en)"]
    try process.run()
    defer {
        if process.isRunning { process.terminate() }
    }

    let app = AXUIElementCreateApplication(process.processIdentifier)
    _ = AXUIElementSetMessagingTimeout(AXUIElementCreateSystemWide(), 0.25)
    let setupObserved = waitUntil(45) {
        !process.isRunning || (AXIsProcessTrusted() && showsSetup(app, label: label))
    }
    guard process.isRunning else { throw SmokeFailure.exitedBeforeSetup(process.terminationStatus) }
    guard AXIsProcessTrusted() else { throw SmokeFailure.accessibilityUnavailable }
    guard setupObserved else { throw SmokeFailure.setupTimedOut }
    print("Observed setup button: \(label)")

    guard NSRunningApplication(processIdentifier: process.processIdentifier)?.terminate() == true else {
        throw SmokeFailure.quitRejected
    }
    guard waitUntil(15, condition: { !process.isRunning }) else {
        throw SmokeFailure.quitTimedOut
    }
    guard process.terminationReason == .exit, process.terminationStatus == 0 else {
        throw SmokeFailure.abnormalExit(process.terminationStatus)
    }
    print("Application exited normally")
}

do {
    // The negative control can start successfully but must never count as a ready app.
    do {
        try launchAndQuit(executable: "/usr/bin/true", label: "Create ID")
        fatalError("A process without setup passed the launch check")
    } catch SmokeFailure.exitedBeforeSetup(0) {
        print("Rejected a process that exited before setup")
    }
    try launchAndQuit(executable: CommandLine.arguments[1], label: "Create ID")
} catch {
    FileHandle.standardError.write(Data("macOS release smoke failed: \(error)\n".utf8))
    exit(1)
}
