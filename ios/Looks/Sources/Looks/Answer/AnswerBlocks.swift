import SwiftUI

/// As wide as its words, and at most so wide that two of them stand beside each other; then the words go on below.
struct Column: Layout {
    private static let widest: CGFloat = 168

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        guard let words = subviews.first else { return .zero }
        return words.sizeThatFits(ProposedViewSize(width: min(words.sizeThatFits(.unspecified).width, Self.widest), height: nil))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews.first?.place(at: bounds.origin, proposal: ProposedViewSize(width: min(bounds.width, Self.widest), height: nil))
    }
}

extension String {
    /// With a capital letter, because it begins a line now. Names such as iPhone keep theirs.
    var begun: String {
        guard let first, first.isLowercase, prefix(while: { !$0.isWhitespace }).allSatisfy({ !$0.isUppercase }) else { return self }
        return String(first).uppercased(with: Language.now.locale) + dropFirst()
    }
}
