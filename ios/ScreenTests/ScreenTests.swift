import XCTest

/// Apple's accessibility audit of the first page and of every page of the settings, in English, at the usual and at the largest text size.
/// It runs in a simulator, without a Mac and without a phone: `tools/test-app.sh FreefallScreens`.
@MainActor
final class ScreenTests: XCTestCase {
    private var app = XCUIApplication()
    private var size = ""
    private var found: [String] = []

    override func setUp() { continueAfterFailure = false }

    func testUsualText() throws { try audit(at: "UICTContentSizeCategoryL", called: "usual") }

    func testLargestText() throws { try audit(at: "UICTContentSizeCategoryAccessibilityXXXL", called: "largest") }

    private func audit(at category: String, called name: String) throws {
        size = name
        found = []

        launch(category, nil)
        try look(at: "first")
        try tap("History")
        try look(at: "history")
        // a launch of its own, so that nothing depends on how the sheet before is closed
        launch(category, nil)
        try tap("Settings")
        try look(at: "settings")
        try visit("Appearance", "appearance") {
            try visit("Font", "font") {}
            try visit("Text size", "text size") {}
            try visit("App icon", "icon") {}
        }
        for (row, page) in [
            ("Voice", "voice"), ("Brain", "brain"), ("Memory", "memory"), ("How much should I ask?", "trust"), ("Vault", "vault"), ("Start with buttons", "buttons"),
            ("Alarms", "alarms"), ("Plans", "plans"), ("On the go", "on the go"),
        ] {
            try visit(row, page) {}
        }
        // a simulator has given no permission, so they stand on the page itself and the row to their own page is below them
        try visit("Permissions", "permissions") {}

        // what no tap reaches without a tunnel, and a question, which nobody here would ask
        for page in ["page:setup", "page:pairing", "page:ownKey", "question"] {
            launch(category, page)
            if page == "question" { XCTAssertTrue(app.buttons["Send"].waitForExistence(timeout: 15), "no question came") }
            try look(at: page)
        }

        XCTAssert(found.isEmpty, "\(found.count) findings:\n\(found.joined(separator: "\n"))")
    }

    private func launch(_ category: String, _ page: String?) {
        app.terminate()
        app.launchArguments = ["-AppleLanguages", "(en)", "-AppleLocale", "en_US", "-UIPreferredContentSizeCategoryName", category]
        if let page { app.launchArguments += ["-page", page] }
        app.launch()
    }

    private func tap(_ label: String) throws {
        let button = app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", label)).firstMatch
        if !button.waitForExistence(timeout: 10) {
            // one line each, so that they are found in the log of a run
            for other in app.buttons.allElementsBoundByIndex { print("AUDIT | \(size) | there is a button \"\(other.label)\"") }
            XCTFail("no button \(label) at \(size) text")
        }
        button.tap()
    }

    /// Opens a page from the one that is shown, looks at it and at what lies behind it, and goes back.
    private func visit(_ row: String, _ page: String, then deeper: () throws -> Void) throws {
        try tap(row)
        try look(at: page)
        try deeper()
        app.navigationBars.buttons.element(boundBy: 0).tap()
    }

    /// One screen after the other, down to the end of the page.
    private func look(at page: String) throws {
        // what slides in is measured where it comes to rest
        Thread.sleep(forTimeInterval: 1)
        var shown = app.screenshot().pngRepresentation
        for screen in 1...6 {
            keep(shown, "\(size) \(page) \(screen)")
            try app.performAccessibilityAudit { issue in
                let element = issue.element.map { "\($0.elementType.rawValue) \"\($0.label)\" \(Int($0.frame.width))x\(Int($0.frame.height))" } ?? "no element"
                let finding = "\(self.size) | \(page) | \(issue.compactDescription) | \(element)"
                if !self.found.contains(finding) {
                    self.found.append(finding)
                    print("AUDIT | \(finding)")
                }
                return true
            }
            app.swipeUp()
            Thread.sleep(forTimeInterval: 0.5)
            let next = app.screenshot().pngRepresentation
            if next == shown { return }
            shown = next
        }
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
