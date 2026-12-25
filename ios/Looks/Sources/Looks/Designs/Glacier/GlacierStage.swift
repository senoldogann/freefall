import SwiftUI

/// Ice in which rings of sound have frozen. The voice thaws them.
struct GlacierStage: View {
    let flight: Flight

    var body: some View {
        GeometryReader { area in
            KitLight(shader: ShaderLibrary.bundle(.module).glacier(.boundingRect, .float(min(area.size.width * 0.34, area.size.height * 0.47)), .float(flight.time), .float(flight.level)))
                .overlay { KitPhaseSign(flight: flight, scale: 0.17) }
        }
        .contentShape(.circle)
        .scaleEffect(flight.isPressed ? 0.98 : 1)
    }
}
