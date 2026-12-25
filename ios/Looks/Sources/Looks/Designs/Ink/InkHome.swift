import SwiftUI

/// A page of a book: what is said stands at the top like the first line of a chapter, the drop lies low and to the right, and
/// at the foot are an index of what was asked before and a line to write on.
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
            } else if textSize.isAccessibilitySize {
                // very large words need the page for themselves, so the drop is a small one above them
                Scrolling(fade: Self.fade) { column { drop(132, beyondMargin: 0) } drop: { EmptyView() } }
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
            parts.words.set(for: said, in: textSize)
            parts.question.set(for: said, in: textSize)
            drop()
            parts.permission.dressed(.sealed).padding(.top, 20)
            parts.past(.lines).padding(.top, 20)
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
        case .landed, .failed: 250
        }
    }

    /// The text field sets its text 38 points from the edge, and everything else stands under it.
    private var margin: CGFloat { textSize.isAccessibilitySize ? 16 : 38 }

    private var said: String {
        switch parts.flight.phase {
        case .landed, .failed: parts.flight.status
        case .idle, .listening, .working, .asking: parts.flight.heard
        }
    }

    private static let fade: CGFloat = 40
}
