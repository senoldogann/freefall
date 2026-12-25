import SwiftUI

/// What one sees on the way down: dark above, the horizon glowing below. The closer to the ground, the higher it
/// stands. It moves only while something is going on.
struct AltimeterBackdrop: View {
    let flight: Flight
    @Environment(\.look) private var look
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        MeshGradient(width: 3, height: 4, points: points, colors: colorScheme == .dark ? Self.dusk : Self.day)
            .animation(look.motion.drift, value: flight.altitude)
    }

    private var points: [SIMD2<Float>] {
        // the line where the earth begins, a little lower at the sides because the earth is round
        let horizon = Float(0.88 + 0.08 * flight.altitude)
        let sway = flight.phase.isBusy && !flight.isStill ? Float(sin(flight.time * 0.8)) * 0.035 : 0
        return [
            [0, 0], [0.5, 0], [1, 0],
            [0, 0.38], [0.5 + sway, 0.34], [1, 0.40],
            [0, horizon + 0.02], [0.5 - sway, horizon - 0.05], [1, horizon + 0.02],
            [0, 1], [0.5, 1], [1, 1],
        ]
    }

    private static let dusk = [
        0x040709, 0x05090C, 0x040709,
        0x08171D, 0x0C2129, 0x08171D,
        0x14424D, 0x1C5966, 0x123B45,
        0xE24A12, 0xFF6A2B, 0xD9440F,
    ].map { Shade($0, opacity: 1).color }

    private static let day = [
        0xA9CBD4, 0xB4D3DB, 0xA9CBD4,
        0xCFE2E6, 0xDCEAED, 0xCFE2E6,
        0xEDF3F3, 0xF7F9F8, 0xEDF3F3,
        0xFFB489, 0xFF9862, 0xFFB489,
    ].map { Shade($0, opacity: 1).color }
}
