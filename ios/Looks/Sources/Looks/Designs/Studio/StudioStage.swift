import SwiftUI

/// A loudspeaker of walnut and brass. Its bar of light shows how loud the owner speaks.
struct StudioStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        GeometryReader { area in
            // in the middle of the grille, which ends above the bar
            let knob = min(132, area.size.height * 0.56)
            Rectangle()
                .fill(ShaderLibrary.bundle(.module).grille(.boundingRect, .float(flight.time), .float(flight.level), .color(flight.phase == .failed ? colors.alert : Shade(0xFFB347, opacity: 1).color)))
                .overlay {
                    Circle().fill(ShaderLibrary.bundle(.module).brassKnob(.boundingRect, .float(flight.isPressed ? 1 : 0)))
                        .overlay { KitPhaseSign(flight: flight, scale: 0.36, ink: .onSignal) }
                        .frame(width: knob, height: knob)
                        .offset(y: -min(28, area.size.height * 0.10))
                }
        }
        .contentShape(.rect)
        .accessibilityHidden(true)
    }
}
