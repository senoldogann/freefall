import SwiftUI

/// The pictures for the Dynamic Island and the lock screen. Up to 26 points they are made of few large dots, above of many
/// fine ones, set like stones around a red one.
enum DotsJewel {
    // written down dot by dot
    static let still = DotsPicture([".---.", "-...-", "-...-", "-...-", ".---."], large: 0.9, redSize: 2.6)
    static let lit = DotsPicture([".###.", "#...#", "#...#", "#...#", ".###."], large: 0.9, redSize: 2.6)
    static let arrow = DotsPicture(["..#..", "..#..", "#.#.#", ".###.", "..o.."], large: 0.9, redSize: 1.2)
    // dots that only meet at their corners may be larger
    static let check = DotsPicture(["....#", "...#.", "#.#..", ".o..."], large: 1.15, redSize: 1.45)
    static let cross = DotsPicture(["#...#", ".#.#.", "..o..", ".#.#.", "#...#"], large: 1.15, redSize: 1.5)
    static let question = DotsPicture([".###.", "#...#", "....#", "...#.", "..#..", ".....", "..o.."], large: 0.95, redSize: 1.35)
    static let voice = DotsPicture(["..#..", "#.#.#", "#.#.#", "#.#.#", "..#.."], large: 0.9, redSize: 0)
    /// Cut out of a red plate.
    static let plate = DotsPicture([".###.", "#...#", "....#", "...#.", "..#..", ".....", "..#.."], large: 0.95, redSize: 7.6)

    // drawn with strokes
    static let fineStill = fine(red: .zero, redSize: 4.4) { dot in min(max(0.62 - 0.55 * (dot.length - 2.2) / 6.2, 0.14), 0.9) }
    static let fineLit = fine(red: .zero, redSize: 4.4) { dot in 0.2 + 0.36 * (1 - cos(4 * .pi * (dot.length - 2.2) / 6.4)) }
    static let fineArrow = fine([.line(from: [0, 7], to: [-6, 1]), .line(from: [0, 7], to: [6, 1]), .line(from: [0, 7], to: [0, -8])], joint: [0, 7])
    static let fineCheck = fine([.line(from: [-6, 1], to: [-3, 4]), .line(from: [-3, 4], to: [6, -5])], joint: [-3, 4])
    static let fineCross = fine([.line(from: [-5, -5], to: [5, 5]), .line(from: [-5, 5], to: [5, -5])], joint: .zero)
    static let finePlate: DotsPicture = {
        let strokes: [DotsStroke] = [.bow(around: [0, -2.6], radius: 3, from: .degrees(180), to: .degrees(405)), .line(from: [2.12, -0.48], to: [0, 1.6]), .spot(at: [0, 5], radius: 0.4)]
        return DotsPicture(columns: 17, core: 17, rows: 17, red: .zero, redSize: 17.2) { dot in 0.92 * thickness(of: strokes, at: dot) }
    }()

    /// Without the small dots around the sign: nobody sees them here, and iOS counts what it has to keep.
    private static func fine(_ strokes: [DotsStroke], joint: SIMD2<Double>) -> DotsPicture {
        fine(red: joint, redSize: 2.8) { 0.92 * thickness(of: strokes, at: $0) }
    }

    /// A round field.
    private static func fine(red: SIMD2<Double>, redSize: Double, size: (SIMD2<Double>) -> Double) -> DotsPicture {
        DotsPicture(columns: 17, core: 17, rows: 17, red: red, redSize: redSize) { dot in
            dot.length > 8.6 || (dot - red).length < redSize / 2 + 0.35 ? 0 : size(dot)
        }
    }

    private static func thickness(of strokes: [DotsStroke], at dot: SIMD2<Double>) -> Double {
        min(max(1.6 - (strokes.map { $0.distance(to: dot) }.min() ?? .infinity), 0), 1)
    }
}
