import XCTest

#if IOS_UI_FIXTURES
    extension ProfileUITests {
        func attachSearchHideState(
            _ app: XCUIApplication, name: String, control: XCUIElement
        ) {
            let frame = control.frame
            let viewport = revealViewport(try? app.snapshot())
            XCTAssertTrue(!frame.isEmpty && viewport.contains(frame))
            let status = app.staticTexts["search-recovery-status"]
            let size = status.value as? String ?? "unknown"
            XCTAssertEqual(size, "accessibility-medium")
            let locale = app.launchArguments.contains("(ru)") ? "ru_RU" : "en_US"
            let geometry = XCTAttachment(
                string:
                    "element=\(frame) viewport=\(viewport) locale=\(locale) actualTextSize=\(size)"
            )
            geometry.name = "\(name)-geometry"
            geometry.lifetime = .keepAlways
            add(geometry)
            let screenshot = XCTAttachment(screenshot: app.screenshot())
            screenshot.name = name
            screenshot.lifetime = .keepAlways
            add(screenshot)
        }
    }
#endif
