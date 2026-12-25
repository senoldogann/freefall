import SwiftUI

/// Leads one picture over into the next as a wave from the middle: the further out a dot is, the later it changes. In steps,
/// as a display does.
struct DotsRipple: CustomAnimation {
    /// In a second.
    static let steps = 15.0

    /// In seconds: until the wave is one dot further, and how long a single dot takes.
    private static let delay = 0.02
    private static let change = 0.2

    func animate<V: VectorArithmetic>(value: V, time: TimeInterval, context: inout AnimationContext<V>) -> V? {
        let time = (time * Self.steps).rounded(.up) / Self.steps
        if let picture = value as? DotsPicture { return Self.part(of: picture, after: time) as? V }
        return time < Self.change ? value.scaled(by: Self.part(time, of: Self.change)) : nil
    }

    /// As much of a change as there is by then. Nil when it is complete.
    static func part(of change: DotsPicture, after time: Double) -> DotsPicture? {
        guard change.rows > 0, time < Self.change + delay * change.place(of: 0).length else { return nil }
        return change.scaled(red: part(time, of: Self.change * 2)) { part(time - change.place(of: $0).length * delay, of: Self.change) }
    }

    private static func part(_ time: Double, of duration: Double) -> Double {
        let left = 1 - min(max(time / duration, 0), 1)
        return 1 - left * left
    }
}
