import SwiftUI

/// Everything in one column below the dial, over a bar at the bottom.
struct AltimeterHome: View {
    let parts: HomeParts
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        Scrolling(fade: 56) {
            VStack(spacing: 24) {
                parts.notices
                parts.stage.frame(maxWidth: dial)
                parts.words
                parts.question
                parts.permission
                parts.past(.lines).padding(.top, parts.state.needsPermission ? 0 : 24)
            }
            .multilineTextAlignment(.center)
            .padding(.horizontal, 20)
            .padding(.vertical, 16)
        }
        .safeAreaBar(edge: .bottom) { parts.controls }
    }

    /// Very large text needs the room more than the dial does, and so does what iOS has to be asked for.
    private var dial: CGFloat { textSize.isAccessibilitySize ? 160 : parts.isAskingForPermission ? 210 : 290 }
}
