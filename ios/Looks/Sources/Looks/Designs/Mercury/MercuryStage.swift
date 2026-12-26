import SwiftUI

/// Quicksilver that mirrors the studio. Drops leave it and fall back, and the voice runs over it as a wave.
struct MercuryStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        GeometryReader { area in
            Rectangle()
                .fill(ShaderLibrary.bundle(.module).liquidMetal(
                    .boundingRect, .float(min(area.size.width * 0.37, area.size.height * 0.44)), .float(flight.time), .float(flight.level), .color(colors.ground), .color(colors.card)
                ))
                .frame(width: area.size.width + 40, height: area.size.height + 150)
                // where the metal mirrors the ceiling
                .overlay { KitPhaseSign(flight: flight, scale: 0.15, ink: .onSignal).offset(y: -area.size.height * 0.05) }
                .frame(width: area.size.width, height: area.size.height)
        }
        .contentShape(.circle)
        .scaleEffect(flight.isPressed ? 0.975 : 1)
    }
}
