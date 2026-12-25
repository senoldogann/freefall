import SwiftUI

/// What the display shows in every phase. The red dot is always the point that matters: what to press, what is listening, the
/// tip that falls, the question as a whole, the joint of the sign.
extension DotsPicture {
    /// An uneven number, so that there is a dot in the middle.
    static let displayRows = 23
    /// More than a square has, for a display that is wider than high.
    private static let displayColumns = 55
    private static let rest = 0.15
    private static let full = 0.9

    static func sign(of flight: Flight) -> DotsPicture {
        let picture = switch flight.phase {
        case .idle: atRest
        case .listening: voice(flight.level, time: flight.time)
        case .working: arrow(at: flight.altitude, time: flight.time)
        case .asking: question(time: flight.time)
        case .landed: check
        case .failed: cross
        }
        return flight.isPressed ? picture.pressed : picture
    }

    /// The others grow a little towards the red dot, as if it weighed on them.
    private static let atRest = field(red: .zero, redSize: 3) { dot in rest + 0.42 * pow(max(1 - (dot.length - 1.5) / 12, 0), 1.6) }

    /// Rings run out from the dot, as far as the voice carries.
    private static func voice(_ level: Double, time: Double) -> DotsPicture {
        field(red: .zero, redSize: 3 + 2 * level) { dot in
            let way = max(dot.length - 1.5 - level, 0), reach = 5 + 8.5 * level
            return rest + (0.2 + 0.56 * wave(way / 4.2 - time * 1.6)) * step(from: reach + 1.5, to: reach - 2.5, dot.length)
        }
    }

    /// Falls to the ground row by row. Waves run down the shaft and on ahead of the tip, as the air does that it pushes away.
    private static func arrow(at altitude: Double, time: Double) -> DotsPicture {
        let tip = (9 - 11 * altitude).rounded()
        let head: [DotsStroke] = [.line(from: [0, tip], to: [-6, tip - 6]), .line(from: [0, tip], to: [6, tip - 6])]
        let shaft = DotsStroke.line(from: [0, tip], to: [0, -20])
        let flow = { (way: Double) in wave(way / 4 - time * 1.8) }
        return field(red: [0, tip], redSize: 3) { dot in
            let behind = tip - dot.y, ahead = abs(dot.x) - behind - 2
            let trail = drawn([shaft], at: dot) * min(max(1 - (behind - 5) / 15, 0), 1) * (1 - 0.45 * flow(-behind))
            let air = ahead > 0 ? 0.4 * flow(ahead) * max(1 - ahead / 11, 0) : 0
            let ground = dot.y == Double(displayRows / 2) ? 0.35 : 0
            return rest + max(drawn(head, at: dot), trail, air, ground)
        }
    }

    /// The dot has grown over the whole field, and what is left open in it is the question. It calls with slow waves.
    private static func question(time: Double) -> DotsPicture {
        let size = 20.0
        let strokes: [DotsStroke] = [
            .bow(around: [0, -3.2], radius: 3.6, from: .degrees(180), to: .degrees(405)),
            .line(from: [2.55, -0.65], to: [0, 1.9]), .line(from: [0, 1.9], to: [0, 3]), .spot(at: [0, 7], radius: 0),
        ]
        return DotsPicture(columns: displayColumns, core: displayRows, rows: displayRows, red: .zero, redSize: size) { dot in
            let way = dot.length - size / 2
            guard way < 0 else { return rest + 0.35 * wave(way / 5 - time * 0.7) * max(1 - way / 12, 0) }
            let sign = drawn(strokes, at: dot)
            return sign > 0.1 ? rest + sign : 0
        }
    }

    private static let check = sign([.line(from: [-7, 0], to: [-2, 5]), .line(from: [-2, 5], to: [8, -5])], joint: [-2, 5])
    private static let cross = sign([.line(from: [-6, -6], to: [6, 6]), .line(from: [-6, 6], to: [6, -6])], joint: .zero)

    private static func sign(_ strokes: [DotsStroke], joint: SIMD2<Double>) -> DotsPicture {
        field(red: joint, redSize: 3) { rest + drawn(strokes, at: $0) }
    }

    /// Dots that have no room next to the red one disappear.
    private static func field(red: SIMD2<Double>, redSize: Double, size: (SIMD2<Double>) -> Double) -> DotsPicture {
        DotsPicture(columns: displayColumns, core: displayRows, rows: displayRows, red: red, redSize: redSize) { ($0 - red).length < redSize / 2 + 0.35 ? 0 : size($0) }
    }

    /// How much larger than at rest a dot is because of these strokes.
    private static func drawn(_ strokes: [DotsStroke], at dot: SIMD2<Double>) -> Double {
        let nearest = strokes.map { $0.distance(to: dot) }.min() ?? .infinity
        return min(max(1.95 - nearest, 0), 1) * (full - rest)
    }

    /// From 0 to 1 and back once in every turn.
    private static func wave(_ turns: Double) -> Double { 0.5 - 0.5 * cos(2 * .pi * turns) }

    /// From 0 to 1 without a corner.
    private static func step(from low: Double, to high: Double, _ value: Double) -> Double {
        let part = min(max((value - low) / (high - low), 0), 1)
        return part * part * (3 - 2 * part)
    }
}
