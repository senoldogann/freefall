import SwiftUI

/// The moon in front of the sun. The louder the owner speaks, the farther its light reaches.
struct EclipseStage: View {
    let flight: Flight

    var body: some View {
        GeometryReader { area in
            Rectangle()
                .fill(ShaderLibrary.bundle(.module).corona(
                    .boundingRect, .float(min(area.size.width * 0.27, area.size.height * 0.33)), .float(flight.time), .float(flight.level),
                    .color(Shade(0xFFF6E3, opacity: 1).color), .color(Shade(0xE8A85C, opacity: 1).color)
                ))
                .frame(width: area.size.width + 60, height: area.size.height + 190)
                .overlay { KitPhaseSign(flight: flight, scale: 0.15) }
                .frame(width: area.size.width, height: area.size.height)
        }
        .contentShape(.circle)
        .scaleEffect(flight.isPressed ? 0.975 : 1)
    }
}
