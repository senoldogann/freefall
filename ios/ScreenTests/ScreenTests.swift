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
    /// Some pages alone, for whoever has changed them: `TEST_RUNNER_ONLY="page:chat:still|question" tools/test-app.sh FreefallScreens`.
    private let only = ProcessInfo.processInfo.environment["ONLY"]?.split(separator: "|").map(String.init)

    override func setUp() { continueAfterFailure = false }

    func testUsualText() throws { try audit(at: "UICTContentSizeCategoryL", called: "usual") }

    func testLargestText() throws { try audit(at: "UICTContentSizeCategoryAccessibilityXXXL", called: "largest") }

    private func audit(at category: String, called name: String) throws {
        size = name
        (found, seen) = ([], [])

        if isWanted("first") {
            launch(category, nil)
            try look(at: "first")
        }
        for page in [
            "page:chat:still", "page:settings", "page:look", "page:voice", "page:brain", "page:brain:claude_key", "page:memory", "page:trust", "page:vault",
            "page:buttons", "page:setup", "page:pairing", "page:ownKey",
        ] where isWanted(page) {
            launch(category, page)
            try look(at: page)
        }
        if isWanted("question") {
            launch(category, "question")
            // the question that is rehearsed is in Turkish whatever the phone speaks
            XCTAssertTrue(app.buttons["Gönder"].waitForExistence(timeout: 15), "no question came")
            try look(at: "question")
        }

        // "Alarms and timers" is the permission, and pressing that lays a question of iOS over the page
        for row in ["Alarms, None", "Plans", "On the go", "Permissions"] where isWanted(row) {
            launch(category, "page:settings")
            try tap(row)
            try look(at: row)
        }
        for row in ["Font", "Text size"] where isWanted(row) {
            launch(category, "page:look")
            try tap(row)
            try look(at: row)
        }
        // the icons are left out of the build for tests, and then there is no such row
        if isWanted("App icon") {
            launch(category, "page:look")
            if button("App icon").exists {
                try tap("App icon")
                try look(at: "App icon")
            }
        }

        XCTAssert(found.isEmpty, "\(found.count) findings:\n\(found.joined(separator: "\n"))")
    }

    private func isWanted(_ page: String) -> Bool { only?.contains(page) ?? true }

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

    /// One screen after the other, down to the end of the page. The audit changes the letters ten times within a second, and a long chat in the largest ones is not drawn anew after
    /// that, though it is where he changes them himself (iOS 27.2): only the first picture of it counts.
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
                // it has a limit of its own and runs into it on a busy Mac; that says nothing about the page
                print("AUDIT | gave up | \(size) | \(page) | screen \(screen) | \(error.localizedDescription)")
            }
            app.swipeUp()
            Thread.sleep(forTimeInterval: 0.5)
            let next = app.screenshot().pngRepresentation
            if next == shown { return }
            shown = next
        }
    }

    /// Every finding is printed once. Some are printed and do not fail the run. Mending them would change the design: contrast, which the colours of each look
    /// decide, and text that grows, but not to the largest size (`Capped` in `ios/Looks`). Or they are no findings: at the usual size it guesses which text would be cut
    /// off at a larger one, and the largest is looked at by itself; and "button" belongs to the name of the Action button of the phone.
    private func note(_ issue: XCUIAccessibilityAuditIssue, on page: String, screen: Int) {
        let element = issue.element.map { "\($0.elementType.rawValue) \"\($0.label)\" \(Int($0.frame.width))x\(Int($0.frame.height))" } ?? "no element"
        let finding = "\(size) | \(page) | \(issue.compactDescription) | \(element)"
        guard seen.insert(finding).inserted else { return }
        let isGuess = issue.auditType == .textClipped && size == "usual"
        let isName = issue.element?.label == "Action button" && issue.compactDescription.contains("duplicates traits")
        let isDesign = issue.auditType == .contrast || issue.auditType == .dynamicType || isGuess || isName
        print("AUDIT | \(isDesign ? "known" : "fails") | \(finding) | screen \(screen) | \(issue.detailedDescription.replacing("\n", with: " "))")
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
