import XCTest

// XCUIApplication is main-actor isolated.
@MainActor
final class AppLockUITests: XCTestCase {
    private let pin = "123456"
    private let slotRoot = "--ui-test-slot-root=\(UUID().uuidString)"

    override func setUp() {
        super.setUp()
        continueAfterFailure = false
    }

    func testSkipOpensStartScreen() {
        let app = launch(["--app-lock-new"])
        app.buttons["lock-skip"].tap()
        createIdentity(app)
        XCTAssertTrue(app.staticTexts["peer-id"].waitForExistence(timeout: 10))
        app.terminate()
        app.launchArguments = [slotRoot]
        app.launch()
        XCTAssertTrue(app.staticTexts["peer-id"].waitForExistence(timeout: 10))
        app.terminate()
    }

    func testAppSwitcherCoverDoesNotRequirePin() {
        let app = launch(["--app-lock-off"])
        createIdentity(app)
        XCTAssertTrue(app.staticTexts["peer-id"].waitForExistence(timeout: 30))
        let peerId = app.staticTexts["peer-id"].label
        let cover = app.otherElements["app-switcher-cover"]
        XCTAssertFalse(cover.exists)

        XCUIDevice.shared.press(.home)
        XCTAssertTrue(cover.waitForExistence(timeout: 10))

        app.activate()
        XCTAssertTrue(app.staticTexts["peer-id"].waitForExistence(timeout: 10))
        XCTAssertEqual(app.staticTexts["peer-id"].label, peerId)
        XCTAssertFalse(cover.exists)
        app.terminate()
    }

    func testSetupRejectsShortAndMismatchedPins() {
        // A secure field clears itself when focused again, so each case starts a fresh launch.
        var app = launch(["--app-lock-new"])
        enter(app, "lock-pin", "12345")
        app.buttons["lock-set"].tap()
        XCTAssertEqual(notice(app), "The PIN needs at least 6 digits.")
        app.terminate()
        app = launch(["--app-lock-new"])
        enter(app, "lock-pin", pin)
        enter(app, "lock-pin-repeat", "654321")
        app.buttons["lock-set"].tap()
        XCTAssertEqual(notice(app), "The PINs do not match.")
        XCTAssertFalse(app.staticTexts["peer-id"].exists)
        app.terminate()
    }

    /// A PIN locks every fresh start; nothing private renders before the right PIN.
    func testPinLocksEveryStart() {
        let app = launch(["--app-lock-new"])
        enter(app, "lock-pin", pin)
        enter(app, "lock-pin-repeat", pin)
        app.buttons["lock-set"].tap()
        createIdentity(app)
        XCTAssertTrue(app.staticTexts["peer-id"].waitForExistence(timeout: 30))
        app.terminate()
        app.launchArguments = [slotRoot, "--ui-test-appearance", "-app.appearance", "dark"]
        app.launch()
        XCTAssertTrue(app.staticTexts["app-locked"].waitForExistence(timeout: 10))
        let appearance = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "label == %@", "dark"),
            object: app.staticTexts["effective-appearance"])
        XCTAssertEqual(XCTWaiter.wait(for: [appearance], timeout: 10), .completed)
        XCTAssertFalse(app.staticTexts["peer-id"].exists)
        enter(app, "lock-pin", "000000")
        app.buttons["lock-unlock"].tap()
        XCTAssertEqual(notice(app), "Wrong PIN.")
        XCTAssertFalse(app.staticTexts["peer-id"].exists)
        enter(app, "lock-pin", pin)
        app.buttons["lock-unlock"].tap()
        XCTAssertTrue(app.staticTexts["peer-id"].waitForExistence(timeout: 30))
        // A return within the 60 s background grace keeps the session.
        XCUIDevice.shared.press(.home)
        app.activate()
        XCTAssertTrue(app.staticTexts["peer-id"].waitForExistence(timeout: 10))
        XCTAssertFalse(app.staticTexts["app-locked"].exists)
        app.terminate()
    }

    /// Settings set a PIN, and turn it off only behind the current one.
    func testSettingsSetAndTurnOffPin() {
        let app = XCUIApplication()
        app.launchArguments = ["--app-lock-off", "--device-passcode", slotRoot]
        app.launch()
        createIdentity(app)
        XCTAssertTrue(app.buttons["lock-settings"].waitForExistence(timeout: 10))
        app.buttons["lock-settings"].tap()
        XCTAssertTrue(label(app.staticTexts["lock-mode"], "App lock: off"))
        enter(app, "lock-pin", pin)
        enter(app, "lock-pin-repeat", pin)
        let save = reveal(app.buttons["lock-set"], in: app, fullyVisible: true)
        guard ready(save) else { return }
        save.tap()
        let feedback = app.staticTexts["lock-notice"]
        XCTAssertTrue(
            label(app.staticTexts["lock-mode"], "App lock: PIN"),
            feedback.exists ? feedback.label : "PIN settings did not enter PIN mode")
        enter(app, "lock-pin-current", "000000")
        app.buttons["lock-off"].tap()
        XCTAssertEqual(notice(app), "Wrong PIN.")
        XCTAssertEqual(app.staticTexts["lock-mode"].label, "App lock: PIN")
        enter(app, "lock-pin-current", pin)
        app.buttons["lock-off"].tap()
        XCTAssertTrue(label(app.staticTexts["lock-mode"], "App lock: off"))
        app.terminate()
        app.launchArguments = [slotRoot]
        app.launch()
        XCTAssertTrue(app.staticTexts["peer-id"].waitForExistence(timeout: 10))
        app.terminate()
    }

    /// A changed PIN replaces the old one at the next start.
    func testSettingsChangePin() {
        let app = launch(["--app-lock-new"])
        enter(app, "lock-pin", pin)
        enter(app, "lock-pin-repeat", pin)
        app.buttons["lock-set"].tap()
        createIdentity(app)
        XCTAssertTrue(app.buttons["lock-settings"].waitForExistence(timeout: 30))
        app.buttons["lock-settings"].tap()
        enter(app, "lock-pin-current", pin)
        enter(app, "lock-pin", "654321")
        enter(app, "lock-pin-repeat", "654321")
        app.buttons["lock-set"].tap()
        // The whole form is disabled while the KDF runs.
        let done = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "isEnabled == true"), object: app.buttons["lock-back"])
        XCTAssertEqual(XCTWaiter().wait(for: [done], timeout: 30), .completed)
        XCTAssertFalse(app.staticTexts["lock-notice"].exists)
        app.terminate()
        app.launchArguments = [slotRoot]
        app.launch()
        enter(app, "lock-pin", pin)
        app.buttons["lock-unlock"].tap()
        XCTAssertEqual(notice(app), "Wrong PIN.")
        enter(app, "lock-pin", "654321")
        app.buttons["lock-unlock"].tap()
        XCTAssertTrue(app.staticTexts["peer-id"].waitForExistence(timeout: 30))
        app.terminate()
    }

    /// Without a device passcode, which simulators lack, no PIN can be set.
    func testSetPinNeedsDevicePasscode() {
        let app = XCUIApplication()
        app.launchArguments = ["--app-lock-new", "--no-device-passcode", slotRoot]
        app.launch()
        XCTAssertTrue(app.staticTexts["lock-no-passcode"].waitForExistence(timeout: 10))
        XCTAssertFalse(app.buttons["lock-set"].isEnabled)
        app.terminate()
    }

    /// The device passcode replaces a forgotten PIN and keeps the identity.
    func testPasscodeRecoversForgottenPin() {
        let app = launch(["--app-lock-new"])
        enter(app, "lock-pin", pin)
        enter(app, "lock-pin-repeat", pin)
        app.buttons["lock-set"].tap()
        createIdentity(app)
        XCTAssertTrue(app.staticTexts["peer-id"].waitForExistence(timeout: 30))
        let peer = app.staticTexts["peer-id"].label
        app.terminate()
        app.launchArguments = ["--device-passcode", slotRoot]
        app.launch()
        XCTAssertTrue(app.buttons["lock-device-unlock"].waitForExistence(timeout: 10))
        app.buttons["lock-device-unlock"].tap()
        XCTAssertTrue(app.staticTexts["lock-reset"].waitForExistence(timeout: 10))
        enter(app, "lock-pin", "654321")
        enter(app, "lock-pin-repeat", "654321")
        app.buttons["lock-set"].tap()
        // The current-PIN field returns after the recovery authorization is consumed.
        let current = app.secureTextFields["lock-pin-current"]
        guard current.waitForExistence(timeout: 30) else {
            return XCTFail("PIN recovery did not complete: \(app.debugDescription)")
        }
        let back = app.buttons["lock-back"]
        guard ready(back, timeout: 30, stableFrame: true) else { return }
        back.tap()
        waitGone(back, in: app)
        XCTAssertTrue(label(app.staticTexts["peer-id"], peer), app.debugDescription)
        app.terminate()
        app.launchArguments = [slotRoot]
        app.launch()
        enter(app, "lock-pin", "654321")
        app.buttons["lock-unlock"].tap()
        XCTAssertTrue(label(app.staticTexts["peer-id"], peer))
        app.terminate()
    }

    /// Biometrics replace the PIN: the OS check is the only way in, and turning them off needs a
    /// fresh one.
    func testBiometricsLockEveryStart() {
        let app = launch(["--app-lock-new", "--device-biometrics"])
        app.buttons["lock-biometric"].tap()
        createIdentity(app)
        XCTAssertTrue(app.staticTexts["peer-id"].waitForExistence(timeout: 10))
        app.terminate()
        app.launchArguments = ["--device-passcode", "--device-biometrics", slotRoot]
        app.launch()
        XCTAssertTrue(app.staticTexts["app-locked"].waitForExistence(timeout: 10))
        XCTAssertFalse(app.secureTextFields["lock-pin"].exists)
        app.buttons["lock-device-unlock"].tap()
        XCTAssertTrue(app.buttons["lock-settings"].waitForExistence(timeout: 10))
        app.buttons["lock-settings"].tap()
        XCTAssertTrue(label(app.staticTexts["lock-mode"], "App lock: device biometrics"))
        XCTAssertFalse(app.secureTextFields["lock-pin-current"].exists)
        app.buttons["lock-off"].tap()
        XCTAssertTrue(label(app.staticTexts["lock-mode"], "App lock: off"))
        app.terminate()
        app.launchArguments = [slotRoot]
        app.launch()
        XCTAssertTrue(app.staticTexts["peer-id"].waitForExistence(timeout: 10))
    }

    #if DEBUG && IOS_UI_FIXTURES
        func testLockedScreenInEnglish() {
            captureLockedScreen(language: "en", locale: "en_US", title: "App is locked")
        }

        func testLockedScreenInRussian() {
            captureLockedScreen(language: "ru", locale: "ru_RU", title: russianAppLocked)
        }

        private func captureLockedScreen(language: String, locale: String, title: String) {
            let app = launch(["--app-lock-new"])
            enter(app, "lock-pin", pin)
            enter(app, "lock-pin-repeat", pin)
            app.buttons["lock-set"].tap()
            createIdentity(app)
            XCTAssertTrue(app.staticTexts["peer-id"].waitForExistence(timeout: 30))
            app.terminate()
            app.launchArguments = [
                slotRoot, "--device-passcode", "--ui-test-lock-evidence",
                "-AppleLanguages", "(\(language))", "-AppleLocale", locale,
                "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityM",
            ]
            app.launch()
            defer { app.terminate() }
            guard assertLanguageLock(app, label: title) else { return }
            XCTAssertFalse(app.staticTexts["peer-id"].exists)
            attachLockedScreen(app, language: language, locale: locale)
        }

        private func attachLockedScreen(_ app: XCUIApplication, language: String, locale: String) {
            let recovery = app.buttons["lock-device-unlock"]
            guard ready(recovery) else { return }
            let size = recovery.value as? String ?? "unknown"
            XCTAssertEqual(size, "accessibility-medium")
            let viewport = revealViewport(try? app.snapshot())
            let controls = [
                app.staticTexts["app-locked"], app.secureTextFields["lock-pin"],
                app.buttons["lock-unlock"], recovery,
            ]
            let frames = controls.map(\.frame)
            XCTAssertTrue(frames.allSatisfy { !$0.isEmpty && viewport.contains($0) })
            let bounds = frames.reduce(CGRect.null) { $0.union($1) }
            let name = "app-locked-\(language)"
            let geometry = XCTAttachment(
                string:
                    "element=\(bounds) viewport=\(viewport) locale=\(locale) actualTextSize=\(size)"
            )
            geometry.name = "\(name)-geometry"
            geometry.lifetime = .keepAlways
            add(geometry)
            let screenshot = XCTAttachment(screenshot: app.screenshot())
            screenshot.name = name
            screenshot.lifetime = .keepAlways
            add(screenshot)
        }
    #endif

    private func launch(_ arguments: [String]) -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = arguments + ["--device-passcode", slotRoot]
        app.launch()
        XCTAssertTrue(app.buttons["lock-skip"].waitForExistence(timeout: 10))
        return app
    }

    private func createIdentity(_ app: XCUIApplication) {
        let create = app.buttons["identity-create"]
        XCTAssertTrue(create.waitForExistence(timeout: 30), app.debugDescription)
        if create.exists { create.tap() }
    }

    private func enter(_ app: XCUIApplication, _ field: String, _ text: String) {
        enterAppLockPIN(app, field, text)
    }

    private func label(_ element: XCUIElement, _ text: String) -> Bool {
        let shown = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "label == %@", text), object: element)
        return XCTWaiter().wait(for: [shown], timeout: 30) == .completed
    }

    private func notice(_ app: XCUIApplication) -> String {
        let notice = app.staticTexts["lock-notice"]
        XCTAssertTrue(notice.waitForExistence(timeout: 30))
        return notice.label
    }
}

let russianAppLocked =
    "\u{41f}\u{440}\u{438}\u{43b}\u{43e}\u{436}\u{435}\u{43d}\u{438}\u{435} "
    + "\u{437}\u{430}\u{431}\u{43b}\u{43e}\u{43a}\u{438}\u{440}\u{43e}\u{432}\u{430}\u{43d}\u{43e}"

@MainActor
func assertLanguageLock(_ app: XCUIApplication, label: String) -> Bool {
    let lock = app.staticTexts["app-locked"]
    let localized = XCTNSPredicateExpectation(
        predicate: NSPredicate(format: "exists == true AND label == %@", label), object: lock)
    guard XCTWaiter.wait(for: [localized], timeout: 30) == .completed else {
        XCTFail("Expected localized lock screen: \(app.debugDescription)")
        return false
    }
    XCTAssertFalse(app.buttons["settings-open"].exists)
    return true
}

@MainActor
func enterAppLockPIN(_ app: XCUIApplication, _ field: String, _ text: String) {
    let input = app.secureTextFields[field]
    XCTAssertTrue(input.waitForExistence(timeout: 10))
    revealEditable(input, in: app)
    input.tap()
    let focused = XCTNSPredicateExpectation(
        predicate: NSPredicate(format: "hasKeyboardFocus == 1"), object: input)
    let keyboard = XCTNSPredicateExpectation(
        predicate: NSPredicate(format: "exists == true"), object: app.keyboards.firstMatch)
    guard XCTWaiter.wait(for: [focused, keyboard], timeout: 10) == .completed else {
        XCTFail("PIN field did not receive keyboard focus: \(field)")
        return
    }
    input.typeText(text)
    let populated = XCTNSPredicateExpectation(
        predicate: NSPredicate { object, _ in
            guard let field = object as? XCUIElement, let value = field.value as? String else {
                return false
            }
            return value.count == text.count && value != field.placeholderValue
        }, object: input)
    XCTAssertEqual(XCTWaiter.wait(for: [populated], timeout: 10), .completed, field)
}
