import SwiftUI

/// What a look puts its parts in when they may be higher than the screen: an answer can take ten lines. In a picture it
/// stands still at the top.
public struct Scrolling<Content: View>: View {
    private let fade: CGFloat
    private let content: Content
    /// How much of the fade there is now: none of it where nothing goes on below.
    @State private var shownFade: CGFloat = 0
    @Environment(\.isPicture) private var isPicture

    /// What goes on below vanishes over the last `fade` points above the controls, where two texts would lie on top of each
    /// other. 0 cuts it off. The last thing there is stands there in full.
    public init(fade: CGFloat, @ViewBuilder content: () -> Content) {
        self.fade = fade
        self.content = content()
    }

    public var body: some View {
        faded
            .coordinateSpace(.sight)
            .overlayPreferenceValue(LinePlaces.self) { lines in
                GeometryReader { area in
                    let further = More.hidden(of: lines.map { area[$0] }, in: area.size.height)
                    if further > 0 { MoreBelow(lines: further).frame(maxHeight: .infinity, alignment: .bottom) }
                }
                .allowsHitTesting(false)
            }
    }

    @ViewBuilder
    private var faded: some View {
        if isPicture {
            ViewThatFits(in: .vertical) {
                content.frame(maxHeight: .infinity, alignment: .top)
                Color.clear.overlay(alignment: .top) { content }.modifier(Fading(over: fade))
            }
        } else {
            ScrollView { content }
                .scrollBounceBehavior(.basedOnSize)
                .scrollIndicators(.hidden)
                .onScrollGeometryChange(for: CGFloat.self) { [fade] in min(max($0.below, 0), fade) } action: { shownFade = $1 }
                .modifier(Fading(over: shownFade))
        }
    }
}

extension ScrollGeometry {
    /// How much of the content lies further down than the last line that can be seen.
    fileprivate var below: CGFloat { contentSize.height - (visibleRect.maxY - contentInsets.bottom) }
}

private struct Fading: ViewModifier {
    let over: CGFloat

    init(over: CGFloat) { self.over = over }

    func body(content: Content) -> some View {
        content.mask {
            VStack(spacing: 0) {
                Color.black
                LinearGradient(colors: [.black, .clear], startPoint: .top, endPoint: .bottom).frame(height: over)
            }
            .ignoresSafeArea(edges: [.top, .horizontal])
        }
    }
}
