import SwiftUI

/// The letters of the stage. They are drawn here and not taken from a font, because they are stretched to many times their
/// width while their strokes keep their weight. The bundled fonts only become distorted.
enum PosterLetter: Hashable, Sendable {
    case a, d, e, i, dottedI, l, m, n, o, dottedO, p, r, s, t, u, y, question, space

    /// How heavy the strokes of a word are, in points. `unit` is the width of an O.
    struct Weight: Hashable, Sendable {
        let unit: CGFloat
        var stem: CGFloat { unit * PosterLetter.stem }
        /// Level strokes look heavier than upright ones, so they are a little thinner.
        var bar: CGFloat { unit * 0.31 }
        /// Between a letter and its dot as between two letters.
        var gap: CGFloat { unit * PosterLetter.gap }
        var dot: CGFloat { unit * 0.3 }
    }

    static let stem: CGFloat = 0.385
    static let gap: CGFloat = 0.08

    /// How wide the letter is, where an O is 1.
    var width: CGFloat {
        switch self {
        case .i, .dottedI: Self.stem
        case .space: 0.3
        case .l: 0.86
        case .e: 0.88
        case .s, .t: 0.98
        case .question: 0.98
        case .n: 1.04
        case .y: 1.06
        case .a: 1.08
        case .m: 1.42
        case .d, .o, .dottedO, .p, .r, .u: 1
        }
    }

    /// Below this height, in units, a letter has no room for its strokes and is pressed flat instead.
    private var lowest: CGFloat {
        switch self {
        case .s, .question: 2.1
        case .p, .r: 1.85
        case .a, .dottedO: 1.7
        default: 1.3
        }
    }

    /// The letter from the top left corner of its box, which it fills completely. The dots of Ö and İ are inside, so that a
    /// word is a solid block.
    func outline(height: CGFloat, weight: Weight) -> Path {
        let natural = max(height, lowest * weight.unit)
        let outline = PosterOutline(width: width * weight.unit, height: natural, weight: weight)
        let path = outline.drawn(self)
        return natural > height ? path.applying(CGAffineTransform(scaleX: 1, y: height / natural)) : path
    }
}
