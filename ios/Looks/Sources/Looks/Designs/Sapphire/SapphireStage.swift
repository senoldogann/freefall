import SwiftUI

/// The dial of a watch. Its arc grows as loud as the owner speaks.
struct SapphireStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        GeometryReader { area in
            KitLight(shader: ShaderLibrary.bundle(.module).sapphire(.boundingRect, .float(min(area.size.width * 0.39, area.size.height * 0.47)), .float(flight.time), .float(flight.level), .color(colors.signal)))
                .overlay { KitPhaseSign(flight: flight, scale: 0.17) }
        }
        .contentShape(.circle)
        .scaleEffect(flight.isPressed ? 0.98 : 1)
    }
}
