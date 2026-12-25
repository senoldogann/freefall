import SwiftUI

/// A wire that glows in smoked glass, and trembles with the voice.
struct LampStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        GeometryReader { area in
            KitLight(
                shader: ShaderLibrary.bundle(.module).lamp2(.boundingRect, .float(area.size.height * 0.40), .float(flight.time), .float(flight.level), .color(Shade(0xFF9E2C, opacity: 1).color)),
                beyond: EdgeInsets(top: 110, leading: 30, bottom: 90, trailing: 30)
            )
            .overlay { KitPhaseSign(flight: flight, scale: 0.12).offset(y: area.size.height * 0.10) }
        }
        .contentShape(.rect)
        .scaleEffect(flight.isPressed ? 0.98 : 1)
    }
}
