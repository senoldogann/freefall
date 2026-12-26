import SwiftUI

/// The main screen of a look in small. It is the real one, but nothing on it can be used.
struct HomePicture: View {
    let look: Look
    let family: Family?
    let state: HomeState

    /// The screen of the owner's phone.
    static let screen = CGSize(width: 440, height: 956)

    var body: some View {
        GeometryReader { area in
            HomeScreen(state: state, level: Rehearsal.level, actions: .none)
                .safeAreaPadding(.top, 62)
                .safeAreaPadding(.bottom, 34)
                .frame(width: Self.screen.width, height: Self.screen.height)
                .overlay(alignment: .top) { Capsule().fill(.black).frame(width: 126, height: 37).padding(.top, 14) }
                .modifier(Wearing(look: look, family: family, size: TextSize.medium.step, scheme: look.scheme))
                .environment(\.isPicture, true)
                .scaleEffect(area.size.width / Self.screen.width, anchor: .topLeading)
                .frame(width: area.size.width, height: area.size.height, alignment: .topLeading)
        }
        .aspectRatio(Self.screen, contentMode: .fit)
        .clipped()
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}
