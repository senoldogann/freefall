import SwiftUI

/// A bowl cut into marble, with a hair of gold around it.
struct MarbleStage: View {
    let flight: Flight

    var body: some View {
        GeometryReader { area in
            KitLight(shader: ShaderLibrary.bundle(.module).marble(
                .boundingRect, .float(min(area.size.width * 0.36, area.size.height * 0.44)), .float(flight.time), .float(flight.level), .color(Shade(0xC79A4B, opacity: 1).color)
            ))
            .overlay { KitPhaseSign(flight: flight, scale: 0.17) }
        }
        .contentShape(.circle)
        .scaleEffect(flight.isPressed ? 0.985 : 1)
    }
}
