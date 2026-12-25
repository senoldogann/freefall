import SwiftUI

/// A horizon in dark titanium. The voice runs along it, and in front of it lies the button, turned on a lathe.
struct TitaniumStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        GeometryReader { area in
            KitLight(
                shader: ShaderLibrary.bundle(.module).horizon(.boundingRect, .float(60 + area.size.height * 0.5), .float(flight.time), .float(flight.level), .color(colors.signal)),
                beyond: EdgeInsets(top: 60, leading: 24, bottom: 60, trailing: 24)
            )
            .overlay {
                Circle().fill(ShaderLibrary.bundle(.module).turnedDisc(.boundingRect, .float(flight.isPressed ? 1 : 0)))
                    .frame(width: 168, height: 168)
                    .overlay { KitPhaseSign(flight: flight, scale: 0.32) }
            }
        }
        .contentShape(.rect)
    }
}
