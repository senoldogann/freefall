import SwiftUI

/// The line at the foot of the page. What can be done stands on it, and beside it the colour of the seal when the owner has to
/// decide.
struct InkFoot: View {
    let parts: HomeParts
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        parts.controls
            .dressed(isAsking ? .answering : .bare)
            .background { strokes.padding(.horizontal, isWriting ? 38 : 20).padding(.vertical, 10) }
            // the words of the field begin at the margin by themselves, a button has to be put there
            .padding(.horizontal, isWriting ? 0 : 18)
    }

    private var isAsking: Bool { parts.flight.phase == .asking }
    private var isWriting: Bool { !parts.flight.phase.isBusy }

    /// Lies under the controls the way they lie themselves.
    private var strokes: some View {
        let row = textSize.isAccessibilitySize ? AnyLayout(VStackLayout(spacing: 10)) : AnyLayout(HStackLayout(spacing: 10))
        return row {
            InkLine().fill(.ink).frame(height: 5).frame(maxHeight: .infinity, alignment: .bottom).padding(.bottom, textSize.isAccessibilitySize ? 0 : 5)
            if isAsking { InkCut(corner: 5, specks: 0).fill(.signal).transition(.opacity) }
        }
    }
}
