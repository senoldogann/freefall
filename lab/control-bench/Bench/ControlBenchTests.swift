import XCTest

struct Timing: Encodable {
    let app: String
    let operation: String
    let samplesMs: [Double]
    let note: String
}

func milliseconds(_ duration: Duration) -> Double {
    let parts = duration.components
    return Double(parts.seconds) * 1_000 + Double(parts.attoseconds) / 1e15
}

func timed<Value>(_ body: () throws -> Value) rethrows -> (value: Value, ms: Double) {
    let clock = ContinuousClock()
    let start = clock.now
    let value = try body()
    return (value, milliseconds(clock.now - start))
}

func countNodes(_ node: any XCUIElementSnapshot) -> Int {
    node.children.reduce(1) { $0 + countNodes($1) }
}

/// What a vision model would receive: half resolution, JPEG.
func halfSizeJPEG(_ image: UIImage) -> Data? {
    let size = CGSize(width: image.size.width / 2, height: image.size.height / 2)
    let format = UIGraphicsImageRendererFormat()
    format.scale = 1
    return UIGraphicsImageRenderer(size: size, format: format)
        .jpegData(withCompressionQuality: 0.6) { _ in image.draw(in: CGRect(origin: .zero, size: size)) }
}

@MainActor
func report(_ timing: Timing) throws {
    let json = try JSONEncoder().encode(timing)
    print("BENCH " + String(decoding: json, as: UTF8.self))
}

/// Compares XCTest's public calls with the direct daemon calls on real system apps.
@MainActor
final class ControlBenchTests: XCTestCase {
    private static let repetitions = 8

    override func setUp() { continueAfterFailure = true }

    func testSettings() throws { try benchmarkReading(bundleID: "com.apple.Preferences") }
    func testMaps() throws { try benchmarkReading(bundleID: "com.apple.Maps") }
    func testReminders() throws { try benchmarkReading(bundleID: "com.apple.reminders") }
    func testCalendar() throws { try benchmarkReading(bundleID: "com.apple.mobilecal") }
    func testContacts() throws { try benchmarkReading(bundleID: "com.apple.MobileAddressBook") }

    func testDescribeSnapshotRequest() throws {
        print("BENCH_INFO attributes \(PhoneIO.standardSnapshotAttributes().sorted())")
        print("BENCH_INFO parameters \(PhoneIO.defaultSnapshotParameters())")
    }

    private func benchmarkReading(bundleID: String) throws {
        let app = XCUIApplication(bundleIdentifier: bundleID)
        let launch = timed { app.launch() }
        try report(Timing(app: bundleID, operation: "launch_public", samplesMs: [launch.ms], note: ""))
        _ = PhoneIO.waitForAnimationsToEnd(in: app, deadline: 3)

        let element = try XCTUnwrap(PhoneIO.activeApplicationElements().first {
            PhoneIO.processIdentifier(ofElement: $0) == app.value(forKey: "processID") as? pid_t
        })
        let attributes = PhoneIO.standardSnapshotAttributes()
        let parameters = PhoneIO.defaultSnapshotParameters()
        let reference = try PhoneIO.snapshot(ofElement: element, attributes: attributes, parameters: parameters)
        let nodes = "nodes=\(countNodes(reference))"

        let operations: [(name: String, body: () throws -> Void)] = [
            ("snapshot_public", { _ = try app.snapshot() }),
            ("snapshot_direct", {
                _ = try PhoneIO.snapshot(ofElement: element, attributes: attributes, parameters: parameters)
            }),
            ("active_apps_direct", { _ = PhoneIO.activeApplicationElements() }),
            ("screenshot_public_png", { _ = XCUIScreen.main.screenshot().pngRepresentation }),
            ("screenshot_public_half_jpeg", { _ = try XCTUnwrap(halfSizeJPEG(XCUIScreen.main.screenshot().image)) }),
            ("encode_screen_text", { _ = render(encodeScreen(app: bundleID, root: reference, screen: reference.frame)) }),
            ("settle_animations_direct", { _ = PhoneIO.waitForAnimationsToEnd(in: app, deadline: 3) }),
            ("settle_runloop_direct", { _ = PhoneIO.waitForIdleEventLoop(in: app, deadline: 3) }),
        ]
        for operation in operations {
            let samples = try (0..<Self.repetitions).map { _ in try timed(operation.body).ms }
            try report(Timing(app: bundleID, operation: operation.name, samplesMs: samples, note: nodes))
        }
    }

    func testTouchLatency() throws {
        let app = XCUIApplication(bundleIdentifier: "com.apple.Preferences")
        app.launch()
        let point = CGPoint(x: 220, y: 60)
        let publicTaps = (0..<Self.repetitions).map { _ in
            timed { app.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: point.x, dy: point.y)).tap() }.ms
        }
        try report(Timing(app: "com.apple.Preferences", operation: "tap_public", samplesMs: publicTaps, note: ""))
        let directTaps = try (0..<Self.repetitions).map { _ in
            try timed { try PhoneIO.tap(at: point, holdSeconds: 0.02) }.ms
        }
        try report(Timing(app: "com.apple.Preferences", operation: "tap_direct", samplesMs: directTaps, note: "20 ms hold"))
        let directDrags = try (0..<Self.repetitions).map { index in
            let up = index.isMultiple(of: 2)
            let (low, high) = (CGPoint(x: 220, y: 700), CGPoint(x: 220, y: 300))
            return try timed { try PhoneIO.drag(from: up ? low : high, to: up ? high : low, seconds: 0.1) }.ms
        }
        try report(Timing(app: "com.apple.Preferences", operation: "swipe_direct", samplesMs: directDrags, note: "100 ms drag"))
    }

    func testTypingLatency() throws {
        let text = "yarın saat dokuzda toplantı hatırlat"
        let app = XCUIApplication(bundleIdentifier: "com.apple.Preferences")
        app.launch()
        let field = app.searchFields.firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 10))
        field.tap()
        let typedPublic = timed { field.typeText(text) }
        try report(Timing(app: "com.apple.Preferences", operation: "type_public", samplesMs: [typedPublic.ms], note: "\(text.count) chars, value=\(field.value ?? "nil")"))
        for speed: UInt in [60, 240, 1_000] {
            app.terminate()
            app.launch()
            XCTAssertTrue(field.waitForExistence(timeout: 10))
            field.tap()
            let typed = try timed { try PhoneIO.typeText(text, charactersPerSecond: speed) }
            _ = PhoneIO.waitForIdleEventLoop(in: app, deadline: 2)
            try report(Timing(app: "com.apple.Preferences", operation: "type_direct_\(speed)cps", samplesMs: [typed.ms], note: "\(text.count) chars, value=\(field.value ?? "nil")"))
        }
    }
}
