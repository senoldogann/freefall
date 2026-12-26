import SwiftUI

/// What came of a request: all of it, or of a long one what matters most, with a line that unfolds the rest.
struct Said: View {
    let answer: Answer
    let question: String
    let isUnfolded: Bool
    let unfold: () -> Void
    @Environment(\.multilineTextAlignment) private var alignment

    var body: some View {
        if let under = answer.unfolded {
            if isUnfolded {
                Unfolded(under: under, question: question)
            } else {
                Button(action: unfold) {
                    VStack(alignment: alignment.asHorizontal, spacing: 14) {
                        essence
                        HStack(spacing: 8) {
                            Text("Ayrıntılar")
                            Sign(.unfold)
                        }
                        .typeset(\.heading)
                        .foregroundStyle(.signalText)
                        .frame(minHeight: 44)
                    }
                    .contentShape(.rect)
                }
                .buttonStyle(.plain)
                // it can be pulled up as well
                .simultaneousGesture(DragGesture(minimumDistance: 20).onEnded { if $0.translation.height < -36 { unfold() } })
                .accessibilityHint("Cevabın tamamını açar")
            }
        } else {
            essence.accessibilityElement(children: .combine)
        }
    }

    private var essence: some View {
        VStack(alignment: alignment.asHorizontal, spacing: 8) {
            Text(answer.essence).modifier(Largest(letters: answer.essence.count))
            Text(question).typeset(\.body).foregroundStyle(.soft).modifier(Lesser())
        }
        .fixedSize(horizontal: false, vertical: true)
    }
}

private struct Unfolded: View {
    let under: Answer.Unfolded
    let question: String
    @AccessibilityFocusState private var isReadFirst: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            VStack(alignment: .leading, spacing: 4) {
                if let headline = under.headline { Text(headline).typeset(\.sentence).accessibilityAddTraits(.isHeader) }
                Text(question).typeset(under.headline == nil ? \.sentence : \.detail).foregroundStyle(under.headline == nil ? .ink : .soft).modifier(Lesser())
            }
            .fixedSize(horizontal: false, vertical: true)
            .accessibilityElement(children: .combine)
            .accessibilityFocused($isReadFirst)
            AnswerBlocks(blocks: under.blocks)
        }
        .multilineTextAlignment(.leading)
        .frame(maxWidth: .infinity, alignment: .leading)
        .onAppear { isReadFirst = true }
    }
}

/// He knows what he asked, so it leaves the room to the answer where letters are very large.
private struct Lesser: ViewModifier {
    func body(content: Content) -> some View { content.dynamicTypeSize(...DynamicTypeSize.accessibility1) }
}

/// An answer is the largest text of the page, and larger the shorter it is.
private struct Largest: ViewModifier {
    let letters: Int
    @Environment(\.look) private var look
    @Environment(\.family) private var family
    @Environment(\.dynamicTypeSize) private var textSize

    func body(content: Content) -> some View { content.typeset(look.type.sentence.grown(for: letters, in: family, at: textSize)) }
}

extension Cut {
    /// Only what a look sets in the usual size of a sentence grows. Very large text is large enough, and wide letters are.
    func grown(for letters: Int, in family: Family?, at textSize: DynamicTypeSize) -> Cut {
        guard style == .title2, !textSize.isAccessibilitySize else { return self }
        let isWide = [.wide, .mono, .dots].contains(family ?? self.family)
        return Cut(self.family, letters <= 60 && !isWide ? .largeTitle : letters <= 90 || !isWide ? .title : .title2, weight).tracked(tracking).width(width)
    }
}
