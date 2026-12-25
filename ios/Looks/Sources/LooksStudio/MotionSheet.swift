#if os(macOS)
import Looks
import SwiftUI

/// The stage in moments that a single picture of the screen does not show: every loudness, and one turn of whatever circles.
public struct MotionSheet: View {
    private let taste: Taste

    public static var size: CGSize { CGSize(width: 1240, height: 780) }

    public init(taste: Taste) { self.taste = taste }

    public var body: some View {
        VStack(spacing: 20) {
            HStack(spacing: 20) { ForEach([0, 0.25, 0.5, 0.75, 1], id: \.self) { level in moment(.listening, altitude: 1, level: level, time: Samples.time + level) } }
            HStack(spacing: 20) { ForEach([0, 1, 2, 3, 4], id: \.self) { step in moment(.working, altitude: 0.92 * pow(0.68, step), level: 0, time: Samples.time + step * 0.2) } }
            HStack(spacing: 20) { ForEach([Phase.idle, .asking, .landed, .failed], id: \.self) { phase in moment(phase, altitude: Samples.flight(phase).altitude, level: 0, time: Samples.time) } }
        }
        .frame(width: Self.size.width, height: Self.size.height)
        .background { Rectangle().fill(.ground) }
        .wearing(taste)
        .environment(\.locale, Locale(identifier: "tr_TR"))
    }

    private func moment(_ phase: Phase, altitude: Double, level: Double, time: Double) -> some View {
        var flight = Samples.flight(phase)
        flight.altitude = altitude
        return StagePicture(flight: flight, level: level).environment(\.frozenTime, time).frame(width: 220, height: 220)
    }
}
#endif
