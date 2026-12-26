import SwiftUI

/// The sun of a print, with mist in front of it.
struct VermilionStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        GeometryReader { area in
            KitLight(shader: ShaderLibrary.bundle(.module).redSun(
                .boundingRect, .float(min(area.size.width * 0.36, area.size.height * 0.45)), .float(flight.time), .float(flight.level), .color(colors.signal), .color(colors.ground)
            ))
            .overlay { KitPhaseSign(flight: flight, scale: 0.16, ink: .onSignal).offset(y: -area.size.height * 0.09) }
        }
        .contentShape(.circle)
        .scaleEffect(flight.isPressed ? 0.98 : 1)
    }
}
