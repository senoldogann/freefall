import SwiftUI

/// Everything in one column below the dial, over a bar at the bottom.
struct AltimeterHome: View {
    let parts: HomeParts
    @Environment(\.dynamicTypeSize) private var textSize
    @Environment(\.isBare) private var isBare

    var body: some View {
        Scrolling(fade: 56) {
            VStack(spacing: 24) {
                parts.notices
                parts.stage.frame(maxWidth: dial)
                parts.words
                parts.question
                parts.permission
                parts.ideas(.lines).padding(.top, parts.state.needsPermission ? 0 : 24)
            }
            .multilineTextAlignment(.center)
            .padding(.horizontal, 20)
            .padding(.vertical, 16)
        }
        .safeAreaBar(edge: .bottom) { parts.controls }
        .opacity(isBare ? 0 : 1)
        // the sky steps back behind a long answer
        .background { if parts.answer?.unfolded != nil { Rectangle().fill(.ground).opacity(parts.isUnfolded ? 0.7 : 0.3).ignoresSafeArea() } }
    }

    /// Very large text needs the room more than the dial does, and so does an answer that is unfolded, and what iOS has to be asked for.
    private var dial: CGFloat { parts.isUnfolded ? 116 : textSize.isAccessibilitySize ? 160 : parts.isAskingForPermission ? 210 : parts.state.hasPast ? 340 : 290 }
}
