import SwiftUI

/// A page of a book: what is said stands at the top like the first line of a chapter, the drop lies low and to the right, and
/// at the foot are an index of what was asked before and a line to write on.
struct InkHome: View {
    let parts: HomeParts
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        GeometryReader { area in
            if textSize.isAccessibilitySize {
                Scrolling(fade: 40) { column(margin: 20) { small } below: { EmptyView() } }
            } else {
                Scrolling(fade: 40) { column(margin: Self.margin) { EmptyView() } below: { large(in: area.size) }.frame(minHeight: area.size.height, alignment: .top) }
            }
        }
        .safeAreaInset(edge: .top, spacing: 0) { InkHead(parts: parts, margin: textSize.isAccessibilitySize ? 20 : Self.margin) }
        .safeAreaInset(edge: .bottom, spacing: 0) { InkFoot(parts: parts) }
        .textRenderer(InkLetters())
    }

    /// The text field sets its text this far from the edge, and everything else stands under it.
    static let margin: CGFloat = 38

    private func column(margin: CGFloat, @ViewBuilder above: () -> some View, @ViewBuilder below: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 20) {
            above()
            parts.notices.dressed(.marked)
            parts.words.set(for: said, in: textSize)
            parts.question.set(for: said, in: textSize)
            below()
            parts.permission.dressed(.sealed)
            parts.past(.lines)
        }
        .multilineTextAlignment(.leading)
        .padding(.horizontal, margin)
        .padding(.top, 14)
        .padding(.bottom, 18)
    }

    private func large(in area: CGSize) -> some View {
        let side: CGFloat = parts.flight.phase.isBusy ? min(340, area.width - 90) : parts.flight.phase == .idle ? 296 : 250
        return VStack(spacing: 0) {
            Spacer(minLength: 0)
            parts.stage
                .frame(width: side, height: side)
                .frame(maxWidth: .infinity, alignment: .trailing)
                .padding(.trailing, -Self.margin + 6)
        }
    }

    private var small: some View { parts.stage.frame(width: 132, height: 132).frame(maxWidth: .infinity, alignment: .trailing) }

    private var said: String {
        switch parts.flight.phase {
        case .landed, .failed: parts.flight.status
        default: parts.flight.heard
        }
    }
}

/// The name of the book and the way to the settings.
private struct InkHead: View {
    let parts: HomeParts
    let margin: CGFloat

    var body: some View {
        HStack {
            parts.wordmark.dynamicTypeSize(.large)
            Spacer(minLength: 0)
            // the sign has 12 points of air on each side
            parts.settings.padding(.trailing, -12)
        }
        .dressed(.bare)
        .padding(.horizontal, margin)
        .frame(height: 48)
    }
}

/// The line at the foot of the page. What can be done stands on it, and next to it the seal if the owner has to decide.
private struct InkFoot: View {
    let parts: HomeParts
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        parts.controls
            .dressed(parts.flight.phase == .asking ? .answering : .bare)
            .background { strokes.padding(.horizontal, isWriting ? 18 : 20).padding(.vertical, 10) }
            .padding(.horizontal, isWriting ? 0 : 18)
    }

    private var isWriting: Bool { !parts.flight.phase.isBusy }

    private var strokes: some View {
        let row = textSize.isAccessibilitySize ? AnyLayout(VStackLayout(spacing: 10)) : AnyLayout(HStackLayout(spacing: 10))
        return row {
            InkLine().fill(.ink).frame(height: 5).frame(maxHeight: .infinity, alignment: .bottom).padding(.horizontal, isWriting ? 20 : 0).padding(.bottom, 5)
            if parts.flight.phase == .asking { InkCut(corner: 5).fill(.signal) }
        }
    }
}
