import SwiftUI

/// A word that was cut in two, and whose halves no longer fit.
struct PosterTorn: View {
    let word: PosterWord

    /// How far each half has slipped along the cut, and how far they stand apart, in points.
    private static let slip: CGFloat = 9
    private static let gap: CGFloat = 7

    var body: some View {
        ZStack {
            half(isUpper: true).offset(x: -Self.slip)
            half(isUpper: false).offset(x: Self.slip, y: Self.gap)
        }
        .padding(.bottom, Self.gap)
    }

    private func half(isUpper: Bool) -> some View {
        PosterLine(word: word, heights: PosterHeights(parts: [])).clipShape(Half(isUpper: isUpper))
    }

    /// What lies above or below a cut that falls from the left to the right.
    private struct Half: Shape {
        let isUpper: Bool

        func path(in rect: CGRect) -> Path {
            let end = isUpper ? rect.minY : rect.maxY
            return Path { path in
                path.addLines([
                    CGPoint(x: rect.minX, y: rect.minY + rect.height * 0.4), CGPoint(x: rect.maxX, y: rect.minY + rect.height * 0.62),
                    CGPoint(x: rect.maxX, y: end), CGPoint(x: rect.minX, y: end),
                ])
                path.closeSubpath()
            }
        }
    }
}
