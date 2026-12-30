import SwiftUI

/// A word that is set so wide that it fills its line from edge to edge.
struct PosterWord: Hashable, Sendable {
    let letters: [PosterLetter]

    /// What the poster says in this phase.
    static func of(_ phase: Phase) -> PosterWord {
        PosterWord(letters: Language.now == .turkish ? inTurkish(phase) : inEnglish(phase))
    }

    private static func inTurkish(_ phase: Phase) -> [PosterLetter] {
        switch phase {
        case .idle: [.s, .dottedO, .y, .l, .e]
        case .listening: [.d, .dottedI, .n, .l, .dottedI, .y, .o, .r, .u, .m]
        case .working: [.y, .a, .p, .i, .y, .o, .r, .u, .m]
        case .asking: [.o, .n, .a, .y, .question]
        case .landed: [.o, .l, .d, .u]
        case .failed: [.o, .l, .m, .a, .d, .i]
        }
    }

    private static func inEnglish(_ phase: Phase) -> [PosterLetter] {
        switch phase {
        case .idle: [.s, .a, .y, .space, .i, .t]
        case .listening: [.y, .e, .s, .question]
        case .working: [.o, .n, .space, .i, .t]
        case .asking: [.m, .a, .y, .space, .i, .question]
        case .landed: [.d, .o, .n, .e]
        case .failed: [.s, .o, .r, .r, .y]
        }
    }

    /// All letters are as high as the box.
    func outline(in box: CGRect) -> Path { outline(in: box, heights: letters.map { _ in 1 }) }

    /// Every letter stands on the ground of the box and is as high as its part of it.
    func outline(in box: CGRect, heights: [Double]) -> Path {
        let weight = weight(across: box.width)
        var path = Path()
        var x = box.minX
        for (index, letter) in letters.enumerated() {
            let height = box.height * (index < heights.count ? heights[index] : 1)
            path.addPath(letter.outline(height: height, weight: weight).offsetBy(dx: x, dy: box.maxY - height))
            x += (letter.width + PosterLetter.gap + kern(after: index)) * weight.unit
        }
        return path
    }

    func weight(across width: CGFloat) -> PosterLetter.Weight {
        let units = letters.indices.reduce(-PosterLetter.gap) { $0 + letters[$1].width + PosterLetter.gap + kern(after: $1) }
        return PosterLetter.Weight(unit: width / units)
    }

    /// Slanted letters next to each other move together, so that no hole is left between them.
    private func kern(after index: Int) -> CGFloat {
        guard index + 1 < letters.count else { return 0 }
        return switch (letters[index], letters[index + 1]) {
        case (.y, .a), (.a, .y): -0.17
        default: 0
        }
    }
}

/// How high each letter of a word is, as one value that can be animated.
struct PosterHeights: VectorArithmetic {
    var parts: [Double]

    static let zero = PosterHeights(parts: [])

    static func + (one: PosterHeights, other: PosterHeights) -> PosterHeights { joined(one, other, +) }
    static func - (one: PosterHeights, other: PosterHeights) -> PosterHeights { joined(one, other, -) }

    mutating func scale(by factor: Double) { parts = parts.map { $0 * factor } }

    var magnitudeSquared: Double { parts.reduce(0) { $0 + $1 * $1 } }

    /// The shorter one goes on with zeros: SwiftUI also adds `zero`, which has no letters.
    private static func joined(_ one: PosterHeights, _ other: PosterHeights, _ join: (Double, Double) -> Double) -> PosterHeights {
        PosterHeights(parts: (0..<max(one.parts.count, other.parts.count)).map { index in
            join(index < one.parts.count ? one.parts[index] : 0, index < other.parts.count ? other.parts[index] : 0)
        })
    }
}

/// One word whose letters are each as high as they are told to be.
struct PosterLine: Shape {
    let word: PosterWord
    var heights: PosterHeights

    var animatableData: PosterHeights {
        get { heights }
        set { heights = newValue }
    }

    func path(in rect: CGRect) -> Path { word.outline(in: rect, heights: heights.parts) }
}
