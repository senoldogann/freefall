import SwiftUI

/// How the world lies around the marker, in numbers between which SwiftUI draws. Lengths are points of a stage 300 high,
/// strengths go from 0 to 1.
@Animatable
struct HudPose {
    /// The roll, in degrees to the right.
    var bank: Double
    /// How far the line of the horizon, or of the ground, is below the marker.
    var drop: Double
    /// Half of the opening in the line that the marker flies in.
    var gap: Double
    var line: Double
    /// The ladder of level flight.
    var ladder: Double
    /// The ladder that is the voice, and how loud it is.
    var speech: Double
    var level: Double
    /// The ladder that rushes by in a fall.
    var rush: Double
    var runway: Double
    /// 1 is the top of the jump, 0 the ground.
    var altitude: Double

    /// The radius of the marker's ring. The ground is one ring below its middle when it stands on it.
    static let ring = 42.0
}

extension HudPose {
    /// `reach` is how much world there is below the marker.
    init(_ flight: Flight, reach: Double) {
        let still = HudPose(bank: 0, drop: 0, gap: 116, line: 1, ladder: 0, speech: 0, level: 0, rush: 0, runway: 0, altitude: flight.altitude)
        self = still.with { pose in
            switch flight.phase {
            case .idle:
                pose.ladder = 0.42
            case .listening:
                pose.bank = flight.level * 26 * Self.side(at: flight.time)
                pose.drop = flight.level * 44
                pose.speech = 1
                pose.level = flight.level
            case .working:
                pose.drop = Self.ring + flight.altitude * (reach - Self.ring)
                pose.gap = 0
                pose.rush = 1
                pose.runway = 0.6
            case .landed:
                pose.drop = Self.ring + 2.5
                pose.gap = 0
                pose.runway = 1
            case .asking, .failed:
                pose.line = 0
            }
        }
    }

    /// Leans to the right for a few seconds, then to the left. With Reduce Motion the time is 0, and it stays on one side.
    private static func side(at time: Double) -> Double { time == 0 ? 1 : min(max(sin(time * 0.9) * 1.7, -1), 1) }

    private func with(_ change: (inout HudPose) -> Void) -> HudPose {
        var copy = self
        change(&copy)
        return copy
    }
}
