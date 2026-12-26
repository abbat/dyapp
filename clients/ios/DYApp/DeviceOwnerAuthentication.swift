import Foundation
import LocalAuthentication

@MainActor
enum DeviceOwnerAuthentication {
    #if DEBUG
        static let fakePasscode = ProcessInfo.processInfo.arguments.contains("--device-passcode")
        static let fakeNoPasscode = ProcessInfo.processInfo.arguments.contains(
            "--no-device-passcode")
    #else
        static let fakePasscode = false
        static let fakeNoPasscode = false
    #endif

    static func check() async -> Bool {
        if fakeNoPasscode { return false }
        if fakePasscode { return true }
        let reason = String(localized: "lock.passcode.reason")
        return
            (try? await LAContext().evaluatePolicy(
                .deviceOwnerAuthentication, localizedReason: reason)) ?? false
    }
}
