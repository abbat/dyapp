import XCTest

extension ChatsUITests {
    func auditPhotos(_ app: XCUIApplication, language: String) -> Bool {
        #if IOS_UI_FIXTURES
            if #available(iOS 17.0, *) {
                if language == "en" {
                    let always = app.buttons["photo-policy-always"]
                    guard revealAuditControl(always, in: app, above: true) else { return false }
                    captureAccessibilityProbe(
                        app, type: .contrast, state: "settings-photos-visible-policy-en")
                    let save = app.buttons["media-cache-save"]
                    guard revealAuditControl(save, in: app) else { return false }
                }
                captureAccessibilityProbe(
                    app, type: language == "ru" ? .dynamicType : .contrast,
                    state: "settings-photos-isolated-\(language)")
                guard revealAuditControl(app.staticTexts["media-cache-hint"], in: app) else {
                    return false
                }
            }
        #endif
        auditAccessibility(app, state: "settings-photos-\(language)")
        return true
    }

    private func revealAuditControl(
        _ control: XCUIElement, in app: XCUIApplication, above: Bool = false
    ) -> Bool {
        var visible = false
        reveal(control, in: app, above: above, fullyVisible: true, readOnly: true) { _ in
            visible = control.isEnabled
        }
        return visible
    }
}

extension XCTestCase {
    @MainActor
    func auditAccessibility(_ app: XCUIApplication, state: String) {
        #if IOS_UI_FIXTURES
            guard #available(iOS 17.0, *) else {
                return XCTFail("The native accessibility audit requires iOS 17 or later")
            }
            let started = ProcessInfo.processInfo.systemUptime
            let before = accessibilityViewport(app)
            var capturedUnattributedTypes: Set<UInt64> = []
            do {
                try app.performAccessibilityAudit { issue in
                    let detail = String(issue.detailedDescription.prefix(1_024))
                    var finding = accessibilityFinding(issue, app: app) + "\n" + detail
                    if issue.element == nil {
                        let type = issue.auditType.rawValue
                        finding += "\nbefore: \(before)\nat finding: \(accessibilityViewport(app))"
                        if capturedUnattributedTypes.insert(type).inserted {
                            let image = XCTAttachment(screenshot: app.screenshot())
                            image.name = "accessibility-audit-\(state)-type-\(type)"
                            image.lifetime = .keepAlways
                            self.add(image)
                        }
                    }
                    self.add(accessibilityReceipt(state, started: started, result: finding))
                    return false
                }
            } catch {
                return XCTFail("Accessibility audit for \(state) did not complete: \(error)")
            }
            add(accessibilityReceipt(state, started: started, result: "completed"))
        #endif
    }
}

#if IOS_UI_FIXTURES
    extension XCTestCase {
        @available(iOS 17.0, *)
        @MainActor
        func captureAccessibilityProbe(
            _ app: XCUIApplication, type: XCUIAccessibilityAuditType, state: String
        ) {
            let started = ProcessInfo.processInfo.systemUptime
            let before = accessibilityViewport(app)
            var found = false
            do {
                try app.performAccessibilityAudit(for: type) { issue in
                    let finding = accessibilityFinding(issue, app: app)
                    let detail = String(issue.detailedDescription.prefix(1_024))
                    let viewport = accessibilityViewport(app)
                    let result = "\(finding)\n\(detail)\nbefore: \(before)\nat finding: \(viewport)"
                    self.add(accessibilityReceipt(state, started: started, result: result))
                    if !found {
                        found = true
                        let image = XCTAttachment(screenshot: app.screenshot())
                        image.name = "accessibility-audit-\(state)-first-finding"
                        image.lifetime = .keepAlways
                        self.add(image)
                    }
                    // The unchanged full audit reports failures after the comparison.
                    return true
                }
                let result = found ? "completed with findings" : "clean"
                add(accessibilityReceipt(state, started: started, result: result))
            } catch {
                add(accessibilityReceipt(state, started: started, result: "probe error: \(error)"))
            }
        }
    }

    @available(iOS 17.0, *)
    @MainActor
    private func accessibilityFinding(
        _ issue: XCUIAccessibilityAuditIssue, app: XCUIApplication
    ) -> String {
        let ready = app.staticTexts["app-ready"].firstMatch
        let category = ready.exists ? ready.value as? String ?? "unavailable" : "not-present"
        let audit = "auditType=\(issue.auditType.rawValue) category=\(category)"
        guard let element = issue.element else { return audit }
        let identifier = element.identifier
        let value = String(describing: element.value)
        let debug = String(element.debugDescription.prefix(512))
        return "\(audit) elementType=\(element.elementType.rawValue) frame=\(element.frame)"
            + " identifier=\(identifier) label=\(element.label) value=\(value) debug=\(debug)"
    }

    @MainActor
    private func accessibilityViewport(_ app: XCUIApplication) -> String {
        guard let screen = try? app.snapshot() else { return "snapshot unavailable" }
        let viewport = revealViewport(screen)
        let anchors = revealAnchors(screen, visible: viewport)
        let first = anchors.first.map { String(describing: $0.frame) } ?? "none"
        let last = anchors.last.map { String(describing: $0.frame) } ?? "none"
        return "viewport=\(viewport) anchors=\(anchors.count) first=\(first) last=\(last)"
    }

    private func accessibilityReceipt(
        _ state: String, started: TimeInterval, result: String
    ) -> XCTAttachment {
        let process = ProcessInfo.processInfo
        let elapsed = process.systemUptime - started
        let runtime = process.operatingSystemVersionString
        let summary = "runtime=\(runtime) elapsed=\(elapsed) result=\(result)"
        let receipt = XCTAttachment(string: summary)
        receipt.name = "accessibility-audit-\(state)"
        receipt.lifetime = .keepAlways
        return receipt
    }

    @MainActor
    final class AccessibilityAuditFixtureTests: XCTestCase {
        override func setUp() {
            super.setUp()
            continueAfterFailure = false
        }

        func testNativeAuditorReportsSmallHitRegion() throws {
            guard #available(iOS 17.0, *) else {
                return XCTFail("The native accessibility audit requires iOS 17 or later")
            }
            let app = XCUIApplication()
            app.launchArguments = ["--ui-test-accessibility-audit"]
            app.launch()
            defer { app.terminate() }
            let identifier = "accessibility-audit-small-button"
            let button = app.buttons[identifier]
            guard ready(button, stableFrame: true) else { return }
            let hitRegion = button.frame
            XCTAssertFalse(hitRegion.isEmpty)
            XCTAssertLessThan(min(hitRegion.width, hitRegion.height), 44)

            let started = ProcessInfo.processInfo.systemUptime
            var matches = 0
            try app.performAccessibilityAudit(for: .hitRegion) { issue in
                self.add(
                    accessibilityReceipt(
                        "fixture-observed", started: started,
                        result: accessibilityFinding(issue, app: app)))
                guard issue.auditType == .hitRegion, issue.element?.identifier == identifier else {
                    return false
                }
                matches += 1
                return true
            }
            XCTAssertEqual(matches, 1, "Expected the fixture's small hit region")
            let finding = "hitRegion:\(identifier)"
            add(accessibilityReceipt("fixture", started: started, result: finding))
        }

        func testNativeAuditorAcceptsWrappedCaptions() throws {
            guard #available(iOS 17.0, *) else {
                return XCTFail("The native accessibility audit requires iOS 17 or later")
            }
            let identifiers = [
                "accessibility-audit-saved-limit", "accessibility-audit-employer-notice",
            ]
            for (language, locale) in [("en", "en_US"), ("ru", "ru_RU")] {
                for type in [XCUIAccessibilityAuditType.dynamicType, .contrast] {
                    let app = XCUIApplication()
                    app.launchArguments = [
                        "--ui-test-accessibility-text-audit", "-AppleLanguages", "(\(language))",
                        "-AppleLocale", locale,
                    ]
                    app.launch()
                    defer { app.terminate() }
                    for identifier in identifiers {
                        let caption = reveal(
                            app.staticTexts[identifier], in: app, fullyVisible: true,
                            readOnly: true)
                        guard ready(caption, stableFrame: true) else { return }
                        XCTAssertTrue(revealViewport(try? app.snapshot()).contains(caption.frame))
                    }
                    let started = ProcessInfo.processInfo.systemUptime
                    var findings: [String] = []
                    try app.performAccessibilityAudit(for: type) { issue in
                        let finding = accessibilityFinding(issue, app: app)
                        self.add(
                            accessibilityReceipt(
                                "fixture-captions-\(language)-\(type.rawValue)", started: started,
                                result: finding))
                        guard identifiers.contains(issue.element?.identifier ?? "") else {
                            return false
                        }
                        let image = XCTAttachment(screenshot: app.screenshot())
                        image.name = "fixture-captions-\(language)-\(type.rawValue)-finding"
                        image.lifetime = .keepAlways
                        self.add(image)
                        findings.append(finding)
                        return true
                    }
                    XCTAssertEqual(findings, [])
                }
            }
        }
    }
#endif
