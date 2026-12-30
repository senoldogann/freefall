import XCTest

/// Apple's accessibility audit of the first page and of every page of the settings, in English, at the usual and at the largest text size.
/// It runs in a simulator, without a Mac and without a phone: `tools/test-app.sh FreefallScreens`.
///
/// Every page is opened by a launch of its own, most by a rehearsal of the app (`page:…`) and the others by one tap below it. Going from page to page
/// in one launch broke off at whatever had been scrolled out of reach.
@MainActor
final class ScreenTests: XCTestCase {
    private var app = XCUIApplication()
    private var size = ""
    private var found: [String] = []
    private var seen: Set<String> = []

    override func setUp() { continueAfterFailure = false }

    func testUsualText() throws { try audit(at: "UICTContentSizeCategoryL", called: "usual") }

    func testLargestText() throws { try audit(at: "UICTContentSizeCategoryAccessibilityXXXL", called: "largest") }

    private func audit(at category: String, called name: String) throws {
        size = name
        (found, seen) = ([], [])

        launch(category, nil)
        try look(at: "first")
        for page in [
            "page:history", "page:settings", "page:look", "page:voice", "page:brain", "page:brain:claude_key", "page:memory", "page:trust", "page:vault",
            "page:buttons", "page:setup", "page:pairing", "page:ownKey",
        ] {
            launch(category, page)
            try look(at: page)
        }
        launch(category, "question")
        XCTAssertTrue(app.buttons["Send"].waitForExistence(timeout: 15), "no question came")
        try look(at: "question")

        for row in ["Alarms", "Plans", "On the go", "Permissions"] {
            launch(category, "page:settings")
            try tap(row)
            try look(at: row)
        }
        for row in ["Font", "Text size"] {
            launch(category, "page:look")
            try tap(row)
            try look(at: row)
        }
        // the icons are left out of the build for tests, and then there is no such row
        launch(category, "page:look")
        if button("App icon").exists {
            try tap("App icon")
            try look(at: "App icon")
        }

        XCTAssert(found.isEmpty, "\(found.count) findings:\n\(found.joined(separator: "\n"))")
    }

    private func launch(_ category: String, _ page: String?) {
        app.terminate()
        app.launchArguments = ["-AppleLanguages", "(en)", "-AppleLocale", "en_US", "-UIPreferredContentSizeCategoryName", category]
        if let page { app.launchArguments += ["-page", page] }
        app.launch()
    }

    private func button(_ label: String) -> XCUIElement { app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", label)).firstMatch }

    private func tap(_ label: String) throws {
        let row = button(label)
        if !row.waitForExistence(timeout: 10) {
            // one line each, so that they are found in the log of a run
            for other in app.buttons.allElementsBoundByIndex { print("AUDIT | \(size) | there is a button \"\(other.label)\"") }
            XCTFail("no button \(label) at \(size) text")
        }
        // a row under a bar would give its tap to the bar
        let screen = app.windows.firstMatch.frame.height
        let middle = app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        for _ in 0..<30 where row.frame.midY > screen * 0.85 {
            middle.press(forDuration: 0.1, thenDragTo: middle.withOffset(CGVector(dx: 0, dy: -250)), withVelocity: .slow, thenHoldForDuration: 0.1)
        }
        row.tap()
    }

    /// One screen after the other, down to the end of the page.
    private func look(at page: String) throws {
        // what slides in is measured where it comes to rest
        Thread.sleep(forTimeInterval: 1)
        var shown = app.screenshot().pngRepresentation
        for screen in 1...6 {
            keep(shown, "\(size) \(page) \(screen)")
            do {
                try app.performAccessibilityAudit { issue in
                    self.note(issue, on: page, screen: screen)
                    return true
                }
            } catch {
                // a finding of its own, and the other pages are still looked at
                let finding = "\(size) | \(page) | screen \(screen) | Apple's audit gave up: \(error.localizedDescription)"
                print("AUDIT | fails | \(finding)")
                found.append(finding)
                return
            }
            app.swipeUp()
            Thread.sleep(forTimeInterval: 0.5)
            let next = app.screenshot().pngRepresentation
            if next == shown { return }
            shown = next
        }
    }

    /// Every finding is printed once. Two kinds are printed and do not fail the run, because mending them would change the design: contrast, which the
    /// colours of each look decide, and text that grows, but not to the largest size (`Capped` in `ios/Looks`).
    private func note(_ issue: XCUIAccessibilityAuditIssue, on page: String, screen: Int) {
        let element = issue.element.map { "\($0.elementType.rawValue) \"\($0.label)\" \(Int($0.frame.width))x\(Int($0.frame.height))" } ?? "no element"
        let finding = "\(size) | \(page) | \(issue.compactDescription) | \(element)"
        guard seen.insert(finding).inserted else { return }
        let isDesign = issue.auditType == .contrast || issue.auditType == .dynamicType
        print("AUDIT | \(isDesign ? "design" : "fails") | \(finding) | screen \(screen) | \(issue.detailedDescription.replacing("\n", with: " "))")
        if !isDesign { found.append(finding) }
    }

    /// For a person to look at, where the run names a folder for it.
    private func keep(_ picture: Data, _ name: String) {
        guard let folder = ProcessInfo.processInfo.environment["SCREENS"] else { return }
        let file = URL(filePath: folder).appending(path: "\(name.replacing(":", with: " ")).png")
        do {
            try FileManager.default.createDirectory(atPath: folder, withIntermediateDirectories: true)
            try picture.write(to: file)
        } catch {
            XCTFail("\(name) was not kept: \(error)")
        }
    }
}
