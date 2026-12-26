import SwiftUI

/// What the controls stand on: a solid bar from edge to edge, down to the end of the screen. Two answers share it.
struct PosterBar: View {
    let phase: Phase
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        blocks
            .overlay(alignment: .top) { Rectangle().fill(.ink).frame(height: 3).ignoresSafeArea(edges: .horizontal) }
            .overlay(alignment: .bottomLeading) { if !phase.isBusy && !textSize.isAccessibilitySize { pencil } }
    }

    @ViewBuilder
    private var blocks: some View {
        if phase != .asking {
            Rectangle().fill(.ground).ignoresSafeArea()
        } else if textSize.isAccessibilitySize {
            // very large answers stand below each other
            VStack(spacing: 0) {
                Rectangle().fill(.ground)
                Rectangle().fill(.deep)
            }
            .background { Rectangle().fill(.deep).ignoresSafeArea() }
        } else {
            HStack(spacing: 0) {
                Rectangle().fill(.ground)
                Rectangle().fill(.deep)
            }
            .ignoresSafeArea()
        }
    }

    /// Says that one can write here. It stands where all the other text begins, and the text field after it.
    private var pencil: some View {
        // with larger text it would run into the hint, which does not make room for it
        Sign(.pencil).typeset(\.detail).dynamicTypeSize(...DynamicTypeSize.large).padding(.leading, PosterHome.margin).frame(height: 74 - 8)
    }
}
