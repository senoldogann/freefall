import SwiftUI

/// A prism on a white wall. What the owner says goes in white and comes out in colours.
struct PrismStage: View {
    let flight: Flight

    var body: some View {
        GeometryReader { area in
            KitLight(shader: ShaderLibrary.bundle(.module).prism(.boundingRect, .float(min(area.size.width * 0.44, area.size.height * 0.56)), .float(flight.time), .float(flight.level)))
                .overlay { KitPhaseSign(flight: flight, scale: 0.15).offset(y: area.size.height * 0.10) }
        }
        .contentShape(.rect)
        .scaleEffect(flight.isPressed ? 0.98 : 1)
    }
}
