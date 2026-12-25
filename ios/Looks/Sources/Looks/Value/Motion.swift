import SwiftUI

/// How a look moves between two states. What moves on and on is drawn from `Flight.time` instead.
public struct Motion: Hashable, Sendable {
    /// Something heavy coming to rest, such as a needle.
    public let settle: Animation
    /// Parts of the screen making room for each other when the phase changes.
    public let flow: Animation
    /// Controls under the finger.
    public let quick: Animation
    /// The backdrop following the flight.
    public let drift: Animation
    /// How cards, lists and the like come and go.
    public let entrance: Entrance
    /// How the words and the question take each other's place.
    public let wording: Entrance
    /// How often in a second the stage and the backdrop are drawn while something is going on.
    public let stageRate: Double
    public let backdropRate: Double

    /// Follows the voice from one frame to the next.
    public static let voice = Animation.linear(duration: 0.09)

    /// What every look becomes with Reduce Motion: a short fade.
    var calmed: Motion {
        let fade = Animation.easeInOut(duration: 0.2)
        return Motion(settle: fade, flow: fade, quick: fade, drift: fade, entrance: .fade, wording: .fade, stageRate: stageRate, backdropRate: backdropRate)
    }
}

/// How a part comes in; it leaves the same way.
public enum Entrance: Hashable, Sendable {
    case fade
    /// From this many points below.
    case rise(CGFloat)
    /// From this part of its size.
    case grow(CGFloat)
    /// From this many points to the side it is read from.
    case slide(CGFloat)
    /// Out of a blur of this many points.
    case focus(CGFloat)
}

struct Entering: Transition {
    let entrance: Entrance

    func body(content: Content, phase: TransitionPhase) -> some View {
        content
            .opacity(phase.isIdentity ? 1 : 0)
            .offset(offset(phase))
            .scaleEffect(scale(phase))
            .blur(radius: blur(phase))
    }

    private func offset(_ phase: TransitionPhase) -> CGSize {
        switch entrance {
        case let .rise(points) where !phase.isIdentity: CGSize(width: 0, height: points)
        case let .slide(points) where !phase.isIdentity: CGSize(width: -points, height: 0)
        default: .zero
        }
    }

    private func scale(_ phase: TransitionPhase) -> CGFloat {
        if case let .grow(size) = entrance, !phase.isIdentity { size } else { 1 }
    }

    private func blur(_ phase: TransitionPhase) -> CGFloat {
        if case let .focus(points) = entrance, !phase.isIdentity { points } else { 0 }
    }
}
