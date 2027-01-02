import Foundation

let minimumIOSMajorVersion = 15

func supportedIOSVersion(_ version: OperatingSystemVersion?) -> Bool {
    guard let version else { return false }
    return version.majorVersion >= minimumIOSMajorVersion
}

func requireSupportedIOSVersion(
    _ version: OperatingSystemVersion? = ProcessInfo.processInfo.operatingSystemVersion
) {
    precondition(supportedIOSVersion(version), "iOS 15 is required")
}
