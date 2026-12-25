import SwiftUI

// What a flight looks like through the pane, in numbers between which SwiftUI draws.

/// How the world lies around the marker.
@Animatable
struct HudAttitude {
    /// The roll, in degrees to the right.
    var bank: Double
    /// How far the line of the horizon, or of the ground, is below the marker, in points of a stage 300 high.
    var drop: Double

    /// The radius of the marker's ring. It stands on the ground when the line is just below that.
    static let ring = 42.0
}

extension HudAttitude {
    /// `reach` is how much world there is below the marker.
    init(_ flight: Flight, reach: Double) {
        switch flight.phase {
        case .idle, .asking, .failed: self.init(bank: 0, drop: 0)
        // a tilting horizon is the last thing for whoever asked for less motion; the rungs show the voice, too
        case .listening where flight.isStill: self.init(bank: 0, drop: 0)
        case .listening: self.init(bank: flight.level * 26 * Self.side(at: flight.time), drop: flight.level * 44)
        case .working: self.init(bank: 0, drop: Self.ring + flight.altitude * (reach - Self.ring))
        case .landed: self.init(bank: 0, drop: Self.ring + 2.5)
        }
    }

    /// Leans to the right for a few seconds, then to the left.
    private static func side(at time: Double) -> Double { min(max(sin(time * 0.9) * 1.7, -1), 1) }
}

/// What of the world is seen, each from 0 to 1.
@Animatable
struct HudScenery {
    /// The horizon, or the ground.
    var line: Double
    /// Half of the opening in it that the marker flies in, in points of a stage 300 high.
    var gap: Double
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
}

extension HudScenery {
    init(_ flight: Flight) {
        self.init(line: 1, gap: 116, ladder: 0, speech: 0, level: 0, rush: 0, runway: 0, altitude: flight.altitude)
        switch flight.phase {
        case .idle: ladder = 0.42
        case .listening: (speech, level) = (1, flight.level)
        case .working: (gap, rush, runway) = (0, 1, 0.6)
        case .landed: (gap, runway) = (0, 1)
        case .asking, .failed: line = 0
        }
    }
}
