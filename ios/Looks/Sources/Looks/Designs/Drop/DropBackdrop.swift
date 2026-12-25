import SwiftUI

/// Air by day, deep water by night, with a little light from the upper left. It hardly moves, so that the drop does.
struct DropBackdrop: View {
    let flight: Flight
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        let isDark = scheme == .dark
        let sway = flight.isStill ? 0 : 0.03 * sin(flight.time * 0.35)
        ZStack {
            LinearGradient(colors: (isDark ? [0x081614, 0x06110F, 0x030908] : [0xE9F2F0, 0xE3EEEB, 0xD3E4E0]).map { Shade($0, opacity: 1).color }, startPoint: .top, endPoint: .bottom)
            RadialGradient(colors: [Shade(isDark ? 0x1C6A62 : 0xFFFFFF, opacity: isDark ? 0.42 : 0.9).color, .clear], center: UnitPoint(x: 0.2 + sway, y: 0.42), startRadius: 0, endRadius: 380)
        }
    }
}
