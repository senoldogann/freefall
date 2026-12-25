import SwiftUI

/// A ring of thin glass in the colours of a soap bubble.
struct HologramStage: View {
    let flight: Flight
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        GeometryReader { area in
            KitLight(shader: ShaderLibrary.bundle(.module).hologram(
                .boundingRect, .float(min(area.size.width * 0.42, area.size.height * 0.48)), .float(flight.time), .float(flight.level), .float(scheme == .dark ? 1 : 0)
            ))
            .overlay { KitPhaseSign(flight: flight, scale: 0.15) }
        }
        .contentShape(.circle)
        .scaleEffect(flight.isPressed ? 0.98 : 1)
    }
}
