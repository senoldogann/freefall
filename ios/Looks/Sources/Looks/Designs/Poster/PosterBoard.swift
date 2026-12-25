import SwiftUI

/// While something is being done the word falls line after line through the place that the work has reached.
struct PosterWork: View {
    let flight: Flight
    let word: PosterWord
    @Environment(\.look) private var look

    var body: some View {
        let open = PosterBoard.line(at: flight.altitude)
        PosterBoard(word: word, open: open, push: push)
            .animation(flight.isStill ? nil : look.motion.settle, value: open)
    }

    /// A line comes in fast and then stands: two in a second.
    private var push: Double {
        let part = min((flight.time * 2).truncatingRemainder(dividingBy: 1) / 0.34, 1)
        return 1 - pow(1 - part, 3)
    }
}

/// The same word again and again, line over line like on a departure board. Line after line comes in at the top and pushes
/// the others down. One place on the way is wide open: the lower it is, the further the work has come.
struct PosterBoard: Shape {
    let word: PosterWord
    /// Which line is open, counted from the top.
    var open: Double
    /// How far the next line has come in, 0...1.
    let push: Double

    static let lines = 7
    /// How much higher the open line is than the others, and how far away the lines next to it still feel that, in lines.
    private static let swell = 9.0
    private static let reach = 0.62

    /// The line for an altitude: the first at the top of the jump, the last just above the ground. Every step takes a third of
    /// the height that is left, and here it goes one line down.
    static func line(at altitude: Double) -> Double {
        let steps = log(max(altitude, 0.001)) / log(0.68)
        return min(max(steps.rounded(.down), 0), Double(lines - 1))
    }

    var animatableData: Double {
        get { open }
        set { open = newValue }
    }

    func path(in rect: CGRect) -> Path {
        let gap = word.weight(across: rect.width).gap
        var path = Path()
        for line in 0...Self.lines {
            let top = edge(Double(line - 1) + push), bottom = edge(Double(line) + push)
            let height = (bottom - top) * (rect.height + gap) - gap
            guard height > 0.5 else { continue }
            path.addPath(word.outline(in: CGRect(x: rect.minX, y: rect.minY + top * (rect.height + gap), width: rect.width, height: height)))
        }
        return path
    }

    /// Where the upper edge of a line lies, 0...1. Lines are thin except around the open place, where they swell and shrink
    /// again as they pass.
    private func edge(_ line: Double) -> Double {
        let line = min(max(line, 0), Double(Self.lines))
        return (depth(line) - depth(0)) / (depth(Double(Self.lines)) - depth(0))
    }

    private func depth(_ line: Double) -> Double { line + Self.swell * erf((line - open - 0.5) / Self.reach) }
}
