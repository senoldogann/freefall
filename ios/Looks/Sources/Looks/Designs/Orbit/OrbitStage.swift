import SwiftUI

/// A small world by night, with the four signs on their way around it.
struct OrbitStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        GeometryReader { area in
            KitLight(
                shader: ShaderLibrary.bundle(.module).world(.boundingRect, .float(min(area.size.width, area.size.height) * 0.47), .float(flight.time), .float(flight.level), .color(Shade(0x5AA8FF, opacity: 1).color)),
                beyond: EdgeInsets(top: 60, leading: 60, bottom: 60, trailing: 60)
            )
            .overlay { KitPhaseSign(flight: flight, scale: 0.24) }
        }
        .contentShape(.circle)
        .scaleEffect(flight.isPressed ? 0.97 : 1)
    }
}
