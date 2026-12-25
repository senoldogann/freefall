import SwiftUI

/// Where the drop is and what it looks like, in points of the stage.
struct DropForm: Equatable {
    /// The middle of it, from the top of the stage.
    var y: Double
    var radius: Double
    /// 1 is round, more is wide and flat.
    var width: Double
    /// How much still holds it to the ceiling, 0 nothing.
    var hold: Double
    /// 0 is one drop, 1 two of them next to each other.
    var split: Double
    /// How heavily it lies on the ground, 0 not at all.
    var rest: Double

    /// The edge of the water above, which "Freefall" and the settings stand in.
    static let ceiling = 58.0
    /// How far the ground is from the lower edge of the stage.
    static let margin = 22.0

    init(_ flight: Flight, height: Double) {
        let ground = height - Self.margin, room = max(ground - Self.ceiling, 60)
        let hanging = min(room * 0.36, 118)
        switch flight.phase {
        case .idle:
            self.init(y: ground - room * 0.1 - hanging, radius: hanging, width: 0.97, hold: 0.52, split: 0, rest: 0)
        // it grows a little with every word, as if it were about to come off
        case .listening:
            let radius = hanging * (1 + 0.06 * flight.level)
            self.init(y: ground - room * (0.09 - 0.04 * flight.level) - radius, radius: radius, width: 0.96 - 0.05 * flight.level, hold: 0.48 - 0.18 * flight.level, split: 0, rest: 0)
        case .working:
            let radius = min(room * 0.18, 62)
            let top = Self.ceiling + radius + room * 0.1, bottom = ground - radius - room * 0.05
            self.init(y: bottom + (top - bottom) * min(max(flight.altitude, 0), 1), radius: radius, width: 0.94, hold: 0, split: 0, rest: 0)
        case .asking:
            self.init(y: Self.ceiling + room * 0.46, radius: min(room * 0.27, 66), width: 1, hold: 0, split: 1, rest: 0)
        case .landed:
            let radius = min(room * 0.27, 84)
            self.init(y: ground - radius * 0.24, radius: radius, width: 1.16, hold: 0, split: 0, rest: 1)
        case .failed:
            let radius = min(room * 0.24, 74)
            self.init(y: ground - radius * 0.18, radius: radius, width: 1.5, hold: 0, split: 0, rest: 1)
        }
    }

    private init(y: Double, radius: Double, width: Double, hold: Double, split: Double, rest: Double) {
        self.y = y
        self.radius = radius
        self.width = width
        self.hold = hold
        self.split = split
        self.rest = rest
    }

    /// Half of its width and of its height. What it gains in width it loses in height, because it stays the same water.
    var axes: CGSize { CGSize(width: radius * width, height: radius / width) }
    /// How far the two halves are from the middle, and how large each is.
    var apart: Double { split * radius * 1.3 }
    var part: Double { 1 - 0.1 * split }
    /// How much of its lower half is left when it lies on something.
    var belly: Double { 1 - 0.68 * rest }

    typealias Data = AnimatablePair<AnimatablePair<Double, Double>, AnimatablePair<AnimatablePair<Double, Double>, AnimatablePair<Double, Double>>>

    var data: Data {
        get { .init(.init(y, radius), .init(.init(width, hold), .init(split, rest))) }
        set {
            (y, radius) = (newValue.first.first, newValue.first.second)
            (width, hold) = (newValue.second.first.first, newValue.second.first.second)
            (split, rest) = (newValue.second.second.first, newValue.second.second.second)
        }
    }
}
