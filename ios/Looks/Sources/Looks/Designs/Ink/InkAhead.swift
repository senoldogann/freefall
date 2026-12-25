import Foundation
import SwiftUI

/// Water that runs on from the tip of the brush, along the way that is still to be painted.
struct InkAhead: View {
    let painted: Double
    let time: Double

    var body: some View {
        let begin = Double(InkRing.start) * 360 - 90
        InkTrack().mask {
            AngularGradient(stops: (0...60).map { step in Gradient.Stop(color: .black.opacity(wetness(at: Double(step) / 60)), location: Double(step) / 60) }, center: .center, startAngle: .degrees(begin), endAngle: .degrees(begin + 360))
        }
    }

    private func wetness(at place: Double) -> Double {
        let beat = time.truncatingRemainder(dividingBy: Self.period) / Self.period
        // it slows down and fades on the way
        let front = painted + (1.04 - painted) * (1 - (1 - beat) * (1 - beat)), strength = min(beat / 0.12, 1) * (1 - max(beat - 0.55, 0) / 0.45)
        guard place > painted - 0.02, place < front else { return 0 }
        return strength * min((front - place) / 0.05, 1) * max(1 - (front - place) / 0.34, 0)
    }

    private static let period = 1.7
}

/// The whole way as a wash. It is drawn once, only the light on it moves.
private struct InkTrack: View {
    @Environment(\.colors) private var colors

    var body: some View { InkSheet(picture: InkStudio.ring.track.picture(in: colors.palette.signalText.shade(colors.scheme, colors.contrast))) }
}
