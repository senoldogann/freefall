import SwiftUI

/// The word, the text below it, and the foot if there is one. The word gets all the room that the others leave, so that the
/// sheet is always full. When there is too much to read, first the foot leaves the screen and then the word gives way.
struct PosterLayout: Layout {
    /// How much of the sheet is seen at once.
    let sheet: CGFloat
    /// The word is never lower than this, and as long as the text allows it not lower than that.
    let least: CGFloat
    let usual: CGFloat

    /// So much of the foot can always be seen, to be found.
    private static let hint: CGFloat = 110

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout Void) -> CGSize {
        let width = proposal.replacingUnspecifiedDimensions().width
        return CGSize(width: width, height: heights(subviews, width).reduce(0, +))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout Void) {
        var y = bounds.minY
        for (part, height) in zip(subviews, heights(subviews, bounds.width)) {
            part.place(at: CGPoint(x: bounds.minX, y: y), proposal: ProposedViewSize(width: bounds.width, height: height))
            y += height
        }
    }

    private func heights(_ subviews: Subviews, _ width: CGFloat) -> [CGFloat] {
        let others = subviews.dropFirst().map { $0.sizeThatFits(ProposedViewSize(width: width, height: nil)).height }
        let text = others.first ?? 0, foot = others.dropFirst().reduce(0, +)
        let word = max(sheet - text - foot, min(usual, max(least, sheet - text - min(foot, Self.hint))))
        return [word] + others
    }
}
