import SwiftUI

/// What a look puts its parts in when they may be higher than the screen. In a picture it stands still at the top.
public struct Scrolling<Content: View>: View {
    @ViewBuilder let content: Content
    @Environment(\.isPicture) private var isPicture

    public init(@ViewBuilder content: () -> Content) { self.content = content() }

    public var body: some View {
        if isPicture {
            Color.clear.overlay(alignment: .top) { content }.clipped()
        } else {
            ScrollView { content }.scrollBounceBehavior(.basedOnSize).scrollIndicators(.hidden)
        }
    }
}
