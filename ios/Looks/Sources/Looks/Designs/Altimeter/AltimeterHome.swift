import SwiftUI

/// Everything in one column below the dial, over a bar at the bottom.
struct AltimeterHome: View {
    let parts: HomeParts
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        Scrolling {
            VStack(spacing: 24) {
                parts.connection
                // very large text needs the room more than the dial does
                parts.stage.frame(maxWidth: textSize.isAccessibilitySize ? 190 : 290)
                parts.words
                parts.question
                parts.permission
                parts.past(.lines).padding(.top, parts.state.needsPermission ? 0 : 24)
            }
            .multilineTextAlignment(.center)
            .padding(.horizontal, 20)
            .padding(.vertical, 16)
        }
        .mask { Fade().ignoresSafeArea(edges: .top) }
        .safeAreaBar(edge: .bottom) { parts.controls }
    }
}

/// Lets the list vanish before it reaches the glass below it, where two texts would lie on top of each other.
private struct Fade: View {
    var body: some View {
        VStack(spacing: 0) {
            Color.black
            LinearGradient(colors: [.black, .clear], startPoint: .top, endPoint: .bottom).frame(height: 56)
        }
    }
}
