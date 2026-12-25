import SwiftUI

/// What a look draws. Each of the first three is a function of the flight, so that it looks the same in the app, in the
/// settings and in the pictures of LooksShots.
@MainActor
public protocol Drawing: SendableMetatype {
    associatedtype Stage: View
    associatedtype Backdrop: View
    associatedtype Badge: View
    associatedtype Home: View

    /// The big thing in the middle. It is also the talk button: what it covers can be tapped, so give it a `contentShape`.
    @ViewBuilder static func stage(_ flight: Flight) -> Stage

    /// What lies behind the whole screen, up to its edges.
    @ViewBuilder static func backdrop(_ flight: Flight) -> Backdrop

    /// The look in 20 to 48 points, on the black of the Dynamic Island and on the card of the lock screen. It has to be
    /// readable at 20 and to tell a question from everything else. It is still: iOS only fades from one state to the next.
    @ViewBuilder static func badge(_ flight: Flight) -> Badge

    /// Puts the parts on the screen, each exactly once. A part with nothing to show takes no room.
    @ViewBuilder static func home(_ parts: HomeParts) -> Home
}

/// The same without their types, for whoever only knows that it is some look. Letters in a drawing stand where the drawing
/// puts them, so the line height of the text around it ends here.
extension Drawing {
    static func anyStage(_ flight: Flight) -> AnyView { AnyView(stage(flight).lineHeight(nil)) }
    static func anyBackdrop(_ flight: Flight) -> AnyView { AnyView(backdrop(flight).lineHeight(nil)) }
    static func anyBadge(_ flight: Flight) -> AnyView { AnyView(badge(flight).lineHeight(nil)) }
    static func anyHome(_ parts: HomeParts) -> AnyView { AnyView(home(parts)) }
}
