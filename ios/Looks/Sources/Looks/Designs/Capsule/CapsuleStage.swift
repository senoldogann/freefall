import SwiftUI

/// Frosted glass with a ring burning inside it.
struct CapsuleStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        GeometryReader { area in
            KitLight(shader: ShaderLibrary.bundle(.module).capsule(
                .boundingRect, .float(area.size.height * 0.48), .float(flight.time), .float(flight.level), .color(Shade(0xFF7A2F, opacity: 1).color), .float(0)
            ))
            .overlay { KitPhaseSign(flight: flight, scale: 0.13) }
        }
        .contentShape(.rect)
        .scaleEffect(flight.isPressed ? 0.98 : 1)
    }
}
