import SwiftUI

/// What a look puts its parts in when they may be higher than the screen: an answer can take ten lines. In a picture it
/// stands still at the top.
public struct Scrolling<Content: View>: View {
    private let fade: CGFloat
    private let content: Content
    @Environment(\.isPicture) private var isPicture

    /// Everything vanishes over the last `fade` points above the controls, where two texts would lie on top of each other. 0
    /// cuts it off.
    public init(fade: CGFloat, @ViewBuilder content: () -> Content) {
        self.fade = fade
        self.content = content()
    }

    public var body: some View {
        Group {
            if isPicture {
                Color.clear.overlay(alignment: .top) { content }
            } else {
                ScrollView { content }.scrollBounceBehavior(.basedOnSize).scrollIndicators(.hidden)
            }
        }
        .mask {
            VStack(spacing: 0) {
                Color.black
                LinearGradient(colors: [.black, .clear], startPoint: .top, endPoint: .bottom).frame(height: fade)
            }
            .ignoresSafeArea(edges: [.top, .horizontal])
        }
    }
}
