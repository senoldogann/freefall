import XCTest

enum DirectPathError: Error {
    case neverInFront(bundleID: String, waitedMs: Double)
}

/// The path the agent would use: daemon launch, frontmost element, direct snapshot, synthesized touch.
@MainActor
final class DirectPathTests: XCTestCase {
    private let attributes = PhoneIO.standardSnapshotAttributes()
    private let parameters = PhoneIO.defaultSnapshotParameters()

    private static let refusals = ["Don’t Allow", "Don't Allow", "İzin Verme", "Not Now", "Şimdi Değil"]

    override func setUp() async throws {
        PhoneIO.disableIdleWaits()
        // A system alert belongs to SpringBoard, so it hides every app behind the same process.
        for _ in 0..<4 {
            guard let front = PhoneIO.activeApplicationElements().first else { return }
            let screen = try read(front, app: "front")
            guard let refusal = screen.items.first(where: { Self.refusals.contains($0.label) }) else { return }
            print("DIRECT alert '\(screen.items.first?.label ?? "")' answered with '\(refusal.label)'")
            try PhoneIO.tap(at: CGPoint(x: refusal.centerX, y: refusal.centerY), holdSeconds: 0.02)
            try await Task.sleep(for: .milliseconds(700))
        }
    }

    func testOpenAndRead() throws {
        let apps = ["com.apple.reminders", "com.apple.MobileAddressBook", "com.apple.Preferences"]
        for (round, bundleID) in (apps + apps + apps).enumerated() {
            let launch = try timed { try PhoneIO.launchApplication(bundleID, arguments: []) }
            let front = try timed { try waitForFront(bundleID: bundleID) }
            let read = try timed { try readUntilStable(front.value, app: bundleID, deadlineMs: 5_000) }
            print("DIRECT open \(round < apps.count ? "cold" : "warm") \(bundleID) launch=\(Int(launch.ms)) front=\(Int(front.ms)) "
                + "stable_read=\(Int(read.ms)) reads=\(read.value.reads) items=\(read.value.screen.items.count) "
                + "total=\(Int(launch.ms + front.ms + read.ms)) ms")
        }
    }

    func testTouchLoop() throws { try walkSettings(method: "touch") { node in
        try PhoneIO.tap(at: CGPoint(x: node.frame.midX, y: node.frame.midY), holdSeconds: 0.02)
    } }

    func testActivateLoop() throws { try walkSettings(method: "activate") { node in try PhoneIO.activateNode(node) } }

    /// Settings > General > About and back twice: six navigation steps, each measured end to end.
    private func walkSettings(method: String, press: (any XCUIElementSnapshot) throws -> Void) throws {
        let bundleID = "com.apple.Preferences"
        try PhoneIO.launchApplication(bundleID, arguments: [])
        let app = try waitForFront(bundleID: bundleID)
        // The app reopens where it was left, so walk back to the first page before measuring.
        for _ in 0..<4 {
            let here = try readUntilStable(app, app: bundleID, deadlineMs: 3_000).screen
            guard !here.items.contains(where: { ["Accessibility", "Erişilebilirlik"].contains($0.label) && $0.role == "button" }) else { break }
            let back = try XCTUnwrap(here.items.first { $0.role == "button" && $0.centerY < 130 && $0.centerX < 120 }, render(here))
            try PhoneIO.tap(at: CGPoint(x: back.centerX, y: back.centerY), holdSeconds: 0.02)
            Thread.sleep(forTimeInterval: 0.8)
        }
        for names in [["General", "Genel"], ["About", "Hakkında"], ["General", "Genel"], ["Settings", "Ayarlar"], ["Accessibility", "Erişilebilirlik"], ["Settings", "Ayarlar"]] {
            let seen = try readUntilStable(app, app: bundleID, deadlineMs: 3_000).screen
            let root = try PhoneIO.snapshot(ofElement: app, attributes: attributes, parameters: parameters)
            let node = try XCTUnwrap(control(named: names, in: root), "\(names) missing: \(render(seen))")
            let pressed = try timed { try press(node) }
            let after = try timed { try readUntilChanged(app, from: seen, app: bundleID, deadlineMs: 3_000) }
            print("DIRECT \(method) '\(names[0])' press=\(Int(pressed.ms)) settle_and_read=\(Int(after.ms)) reads=\(after.value.reads) "
                + "changed=\(after.value.screen != seen) items=\(after.value.screen.items.count) step=\(Int(pressed.ms + after.ms)) ms")
        }
    }

    private func control(named names: [String], in node: any XCUIElementSnapshot) -> (any XCUIElementSnapshot)? {
        if node.elementType == .button, names.contains(node.label), node.frame.width > 1 { return node }
        return node.children.lazy.compactMap { self.control(named: names, in: $0) }.first
    }

    /// In front means: the frontmost accessibility process is this app's own process, and it answers.
    private func waitForFront(bundleID: String) throws -> NSObject {
        let app = XCUIApplication(bundleIdentifier: bundleID)
        let clock = ContinuousClock()
        let start = clock.now
        while milliseconds(clock.now - start) < 8_000 {
            if let front = PhoneIO.activeApplicationElements().first,
               app.state == .runningForeground,
               PhoneIO.processIdentifier(ofElement: front) == app.value(forKey: "processID") as? pid_t,
               (try? read(front, app: bundleID)) != nil { return front }
            Thread.sleep(forTimeInterval: 0.02)
        }
        throw DirectPathError.neverInFront(bundleID: bundleID, waitedMs: milliseconds(clock.now - start))
    }

    private func read(_ element: NSObject, app: String) throws -> ScreenText {
        let root = try PhoneIO.snapshot(ofElement: element, attributes: attributes, parameters: parameters)
        return encodeScreen(app: app, root: root, screen: root.frame)
    }

    private func readUntilStable(_ element: NSObject, app: String, deadlineMs: Double) throws -> (screen: ScreenText, reads: Int) {
        var previous = try read(element, app: app)
        var reads = 1
        let clock = ContinuousClock()
        let start = clock.now
        while milliseconds(clock.now - start) < deadlineMs {
            Thread.sleep(forTimeInterval: 0.03)
            let current = try read(element, app: app)
            reads += 1
            if current == previous, !current.items.isEmpty { return (current, reads) }
            previous = current
        }
        return (previous, reads)
    }

    /// After a touch: wait for the first difference, then for two equal reads.
    private func readUntilChanged(
        _ element: NSObject, from old: ScreenText, app: String, deadlineMs: Double
    ) throws -> (screen: ScreenText, reads: Int) {
        let clock = ContinuousClock()
        let start = clock.now
        var reads = 0
        while milliseconds(clock.now - start) < deadlineMs {
            reads += 1
            if try read(element, app: app) != old {
                let stable = try readUntilStable(element, app: app, deadlineMs: deadlineMs)
                return (stable.screen, stable.reads + reads)
            }
        }
        return (old, reads)
    }
}
