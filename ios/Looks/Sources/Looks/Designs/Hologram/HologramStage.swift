import SwiftUI

/// A ring laid out of thin layers of lavender glass. The voice runs around it.
struct HologramStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        GeometryReader { area in
            KitLight(shader: ShaderLibrary.bundle(.module).hologram(
                .boundingRect, .float(min(area.size.width * 0.42, area.size.height * 0.48)), .float(flight.time), .float(flight.level), .color(colors.ground), .float(scheme == .dark ? 1 : 0)
            ))
            .overlay { KitPhaseSign(flight: flight, scale: 0.15) }
        }
        .contentShape(.circle)
        .scaleEffect(flight.isPressed ? 0.98 : 1)
    }
}
