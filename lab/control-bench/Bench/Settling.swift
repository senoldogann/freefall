import XCTest

struct Settled {
    let screen: ScreenText
    let nodes: Int
    let ms: Double
    let reads: Int
    let isStable: Bool
}

/// Reads the screen until two reads in a row are identical, instead of waiting for XCTest's "idle".
@MainActor
func settle(_ app: XCUIApplication, bundleID: String, deadlineMs: Double) throws -> Settled {
    let clock = ContinuousClock()
    let start = clock.now
    var previous: ScreenText?
    var reads = 0
    while true {
        let root = try app.snapshot()
        let current = encodeScreen(app: bundleID, root: root, screen: root.frame)
        reads += 1
        let elapsed = milliseconds(clock.now - start)
        let isStable = previous == current && !current.items.isEmpty
        if isStable || elapsed >= deadlineMs {
            return Settled(screen: current, nodes: countNodes(root), ms: elapsed, reads: reads, isStable: isStable)
        }
        previous = current
        Thread.sleep(forTimeInterval: 0.03)
    }
}
