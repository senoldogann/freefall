import SwiftUI

/// What one sees on the way down: dark above, the horizon glowing below. The closer to the ground, the higher it
/// stands. It moves only while something is going on.
struct Sky: View {
    let altitude: Double
    let isMoving: Bool
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.accessibilityReduceMotion) private var isStill

    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 24, paused: !isMoving || isStill)) { timeline in
            let time = timeline.date.timeIntervalSinceReferenceDate
            MeshGradient(width: 3, height: 4, points: points(time), colors: colorScheme == .dark ? Self.dusk : Self.day)
        }
        .animation(.smooth(duration: 0.9), value: altitude)
        .ignoresSafeArea()
        .accessibilityHidden(true)
    }

    private func points(_ time: Double) -> [SIMD2<Float>] {
        // the line where the earth begins, a little lower at the sides because the earth is round
        let horizon = Float(0.88 + 0.08 * altitude)
        let sway = isMoving && !isStill ? Float(sin(time * 0.8)) * 0.035 : 0
        return [
            [0, 0], [0.5, 0], [1, 0],
            [0, 0.38], [0.5 + sway, 0.34], [1, 0.40],
            [0, horizon + 0.02], [0.5 - sway, horizon - 0.05], [1, horizon + 0.02],
            [0, 1], [0.5, 1], [1, 1],
        ]
    }

    private static let dusk: [Color] = [
        Color(hex: 0x040709), Color(hex: 0x05090C), Color(hex: 0x040709),
        Color(hex: 0x08171D), Color(hex: 0x0C2129), Color(hex: 0x08171D),
        Color(hex: 0x14424D), Color(hex: 0x1C5966), Color(hex: 0x123B45),
        Color(hex: 0xE24A12), Color(hex: 0xFF6A2B), Color(hex: 0xD9440F),
    ]

    private static let day: [Color] = [
        Color(hex: 0xA9CBD4), Color(hex: 0xB4D3DB), Color(hex: 0xA9CBD4),
        Color(hex: 0xCFE2E6), Color(hex: 0xDCEAED), Color(hex: 0xCFE2E6),
        Color(hex: 0xEDF3F3), Color(hex: 0xF7F9F8), Color(hex: 0xEDF3F3),
        Color(hex: 0xFFB489), Color(hex: 0xFF9862), Color(hex: 0xFFB489),
    ]
}

extension Color {
    init(hex: UInt32) {
        self.init(.sRGB, red: Double(hex >> 16 & 0xFF) / 255, green: Double(hex >> 8 & 0xFF) / 255, blue: Double(hex & 0xFF) / 255)
    }
}

extension Assistant {
    /// 1 is the top of the jump, 0 the ground. The way down is never known, so every step takes a third of what is left.
    var altitude: Double {
        switch phase {
        case .idle, .landed: 0
        case .listening: 1
        case .working, .asking: 0.92 * pow(0.68, Double(steps))
        case .failed: 0.5
        }
    }
}
