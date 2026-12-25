import SwiftUI

/// A loudspeaker of walnut and brass. Its bar of light shows how loud the owner speaks.
struct StudioStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        Rectangle()
            .fill(ShaderLibrary.bundle(.module).grille(.boundingRect, .float(flight.time), .float(flight.level), .color(Shade(0xFFB347, opacity: 1).color)))
            .overlay {
                // a knob in the middle of the grille
                Circle().fill(ShaderLibrary.bundle(.module).brassKnob(.boundingRect, .float(flight.isPressed ? 1 : 0)))
                    .frame(width: 132, height: 132)
                    .overlay { KitPhaseSign(flight: flight, scale: 0.32, ink: .onSignal) }
                    .offset(y: -28)
            }
            .contentShape(.rect)
            .accessibilityHidden(true)
    }
}
