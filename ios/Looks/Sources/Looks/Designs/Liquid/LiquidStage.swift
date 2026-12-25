import SwiftUI

/// A thick lens that hangs in the air and bends the rings of sound that run through behind it.
struct LiquidStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        GeometryReader { area in
            let radius = min(area.size.width * 0.35, area.size.height * 0.42)
            // the rings and the shadow need more room than what can be tapped
            Rectangle()
                .fill(ShaderLibrary.bundle(.module).liquidLens(
                    .boundingRect, .float(radius), .float(flight.time), .float(flight.level),
                    .color(colors.ground), .color(colors.deep), .color(colors.signal), .float(scheme == .dark ? 1 : 0)
                ))
                .frame(width: area.size.width + 40, height: area.size.height + 150)
                .overlay { KitPhaseSign(flight: flight, scale: 0.17) }
                .frame(width: area.size.width, height: area.size.height)
        }
        .contentShape(.circle)
        .scaleEffect(flight.isPressed ? 0.975 : 1)
    }
}
