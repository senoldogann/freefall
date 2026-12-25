import SwiftUI

/// All that a field of dots can show: how large each of its dots is, and where the red one is, which may outgrow its place.
/// Dots never move, they only change their size.
struct DotsPicture: Equatable, Sendable {
    let columns: Int
    /// Columns in the middle that are seen in every place. The others are for a place that is wider than high.
    let core: Int
    /// Row by row, in parts of the way from one dot to the next.
    private(set) var sizes: [Double]
    /// Where the red dot is, from the middle of the field to the right and down.
    private(set) var red: SIMD2<Double>
    private(set) var redSize: Double

    var rows: Int { columns == 0 ? 0 : sizes.count / columns }

    /// Asks for the size of every dot by its place, from the middle of the field to the right and down.
    init(columns: Int, core: Int, rows: Int, red: SIMD2<Double>, redSize: Double, size: (SIMD2<Double>) -> Double) {
        let sizes = (0..<columns * rows).map { size(Self.place(of: $0, columns: columns, rows: rows)) }
        self.init(columns: columns, core: core, sizes: sizes, red: red, redSize: redSize)
    }

    /// A small picture, written down dot by dot: "#" is a large dot, "-" a small one and "." none at all. "o" is the red one,
    /// which is in the middle if it is not written.
    init(_ lines: [String], large: Double, redSize: Double) {
        let signs = lines.flatMap(Array.init), columns = signs.count / max(lines.count, 1)
        let red = signs.firstIndex(of: "o").map { Self.place(of: $0, columns: columns, rows: lines.count) }
        self.init(columns: columns, core: columns, sizes: signs.map { $0 == "#" ? large : $0 == "-" ? 0.42 : 0 }, red: red ?? .zero, redSize: redSize)
    }

    private init(columns: Int, core: Int, sizes: [Double], red: SIMD2<Double>, redSize: Double) {
        self.columns = columns
        self.core = core
        self.sizes = sizes
        self.red = red
        self.redSize = redSize
    }

    /// Where a dot is, from the middle of the field to the right and down.
    func place(of index: Int) -> SIMD2<Double> { Self.place(of: index, columns: columns, rows: rows) }

    /// Every dot by a factor of its own.
    func scaled(red factor: Double, dots: (Int) -> Double) -> Self {
        DotsPicture(columns: columns, core: core, sizes: sizes.indices.map { sizes[$0] * dots($0) }, red: red * factor, redSize: redSize * factor)
    }

    /// Under a finger the red dot gives way, and the others around it rise.
    var pressed: Self {
        let sizes = sizes.indices.map { index in
            max(sizes[index], min(sizes[index] + 0.35 * max(1 - abs((place(of: index) - red).length - redSize / 2 - 1.5) / 2.5, 0), 0.9))
        }
        return DotsPicture(columns: columns, core: core, sizes: sizes, red: red, redSize: redSize * 0.8)
    }

    /// Without the red dot, and nothing but the red dot.
    var white: Self { DotsPicture(columns: columns, core: core, sizes: sizes, red: red, redSize: 0) }
    var redOnly: Self { DotsPicture(columns: columns, core: core, sizes: sizes.map { _ in 0 }, red: red, redSize: redSize) }

    private static func place(of index: Int, columns: Int, rows: Int) -> SIMD2<Double> {
        SIMD2(Double(index % columns) - Double(columns - 1) / 2, Double(index / columns) - Double(rows - 1) / 2)
    }
}

/// So that iOS can lead one picture over into the next.
extension DotsPicture: VectorArithmetic {
    static let zero = DotsPicture(columns: 0, core: 0, sizes: [], red: .zero, redSize: 0)

    static func + (one: Self, other: Self) -> Self { one.joined(with: other, +) }
    static func - (one: Self, other: Self) -> Self { one.joined(with: other, -) }

    mutating func scale(by factor: Double) { self = scaled(red: factor) { _ in factor } }

    var magnitudeSquared: Double { sizes.reduce((red * red).sum() + redSize * redSize) { $0 + $1 * $1 } }

    private func joined(with other: Self, _ join: (Double, Double) -> Double) -> Self {
        // zero has no dots at all, which are as good as dots without a size
        let count = max(sizes.count, other.sizes.count)
        let one = sizes + Array(repeating: 0, count: count - sizes.count), two = other.sizes + Array(repeating: 0, count: count - other.sizes.count)
        return DotsPicture(
            columns: max(columns, other.columns), core: max(core, other.core), sizes: zip(one, two).map(join),
            red: SIMD2(join(red.x, other.red.x), join(red.y, other.red.y)), redSize: join(redSize, other.redSize)
        )
    }
}
