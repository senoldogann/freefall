import SwiftUI

/// What a look draws. Each of the first three is a function of the flight, so that it looks the same in the app, in the
/// settings and in the pictures of LooksShots.
@MainActor
public protocol Drawing: SendableMetatype {
    associatedtype Stage: View
    associatedtype Backdrop: View
    associatedtype Badge: View
    associatedtype Mark: View
    associatedtype Home: View

    /// The big thing in the middle. It is also the talk button: what it covers can be tapped, so give it a `contentShape`.
    @ViewBuilder static func stage(_ flight: Flight) -> Stage

    /// What lies behind the whole screen, up to its edges. It gets neither the clock nor the voice and moves only when the flight
    /// does: whatever changes here is a whole screen to draw, with all the glass on top of it.
    @ViewBuilder static func backdrop(_ flight: Flight) -> Backdrop

    /// The look in 20 to 48 points, on the black of the Dynamic Island and on the card of the lock screen. It has to be
    /// readable at 20 and to tell a question from everything else. iOS only fades from one state to the next; the one thing
    /// that goes on by itself there is `.turning(every:isOn:)`. While something is being done a part of the badge turns, from
    /// 26 points on: that is its size when another app shares the island, and then it is all the owner sees.
    @ViewBuilder static func badge(_ flight: Flight) -> Badge

    /// What is going on, in 24 points on the other side of the camera. The usual one is the sign of the phase, with an arc
    /// that goes round it while something is being done.
    @ViewBuilder static func mark(_ flight: Flight) -> Mark

    /// Puts the parts on the screen, each exactly once. A part with nothing to show takes no room.
    @ViewBuilder static func home(_ parts: HomeParts) -> Home
}

public extension Drawing {
    static func mark(_ flight: Flight) -> some View { PhaseMark(phase: flight.phase) }
}

/// The same without their types, for whoever only knows that it is some look. Letters in a drawing stand where the drawing
/// puts them, so the line height of the text around it ends here.
extension Drawing {
    static func anyStage(_ flight: Flight) -> AnyView { AnyView(stage(flight).lineHeight(nil)) }
    static func anyBackdrop(_ flight: Flight) -> AnyView { AnyView(backdrop(flight).lineHeight(nil)) }
    static func anyBadge(_ flight: Flight) -> AnyView { AnyView(badge(flight).lineHeight(nil)) }
    static func anyMark(_ flight: Flight) -> AnyView { AnyView(mark(flight).lineHeight(nil)) }
    static func anyHome(_ parts: HomeParts) -> AnyView { AnyView(home(parts)) }
}
