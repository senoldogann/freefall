import SwiftUI

/// A page of a book: what is said stands at the top like the first line of a chapter, the drop lies low and to the right, and
/// at the foot are what one could ask and a line to write on.
struct InkHome: View {
    let parts: HomeParts
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        GeometryReader { area in
            let size = area.size
            if size.width > size.height {
                // turned on its side it is an open book: words on the left page, the drop on the right one
                HStack(spacing: 0) {
                    Scrolling(fade: Self.fade) { column { EmptyView() } drop: { EmptyView() } }
                    parts.stage.frame(width: size.height, height: size.height)
                }
            } else if textSize.isAccessibilitySize || parts.isUnfolded {
                // very large words need the page for themselves, and so does a long answer, so the drop is a small one above them
                Scrolling(fade: Self.fade) { column { drop(parts.isUnfolded ? HomeParts.smallStage : 132, beyondMargin: 0) } drop: { EmptyView() } }
            } else {
                Scrolling(fade: Self.fade) {
                    column { EmptyView() } drop: {
                        Spacer(minLength: 0)
                        drop(side(in: size), beyondMargin: margin - 6)
                    }
                    .frame(minHeight: size.height, alignment: .top)
                }
            }
        }
        .safeAreaInset(edge: .top, spacing: 0) { InkHead(parts: parts, margin: margin) }
        .safeAreaInset(edge: .bottom, spacing: 0) { InkFoot(parts: parts) }
        .textRenderer(InkLetters())
    }

    private func column(@ViewBuilder above: () -> some View, @ViewBuilder drop: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            above()
            parts.notices.dressed(.marked).padding(.bottom, 20)
            parts.words.set(for: parts.spoken, in: textSize)
            parts.question.set(for: parts.spoken, in: textSize)
            drop()
            parts.permission.dressed(.sealed).padding(.top, 20)
            parts.ideas(.lines).padding(.top, 20)
        }
        .multilineTextAlignment(.leading)
        .padding(.horizontal, margin)
        .padding(.top, 14)
        .padding(.bottom, 18)
    }

    /// Where it stands nothing else does, so it may reach over the margin of the words.
    private func drop(_ side: CGFloat, beyondMargin: CGFloat) -> some View {
        parts.stage
            .frame(width: side, height: side)
            .frame(maxWidth: .infinity, alignment: .trailing)
            .padding(.trailing, -beyondMargin)
    }

    /// Without the index below it there is room for a large one.
    private func side(in size: CGSize) -> CGFloat {
        switch parts.flight.phase {
        case .listening, .working, .asking: min(340, size.width - 90)
        case .idle: min(parts.isAskingForPermission ? 240 : 296, size.width - 90)
        case .landed, .failed: min(296, size.width - 90)
        }
    }

    /// The text field sets its text 38 points from the edge, and everything else stands under it.
    private var margin: CGFloat { textSize.isAccessibilitySize ? 16 : 38 }

    private static let fade: CGFloat = 40
}
