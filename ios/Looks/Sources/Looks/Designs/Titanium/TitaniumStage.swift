import SwiftUI

/// The button, turned on a lathe.
struct TitaniumStage: View {
    let flight: Flight
    private static let reach = KitReach(share: 0.30, most: 84)

    var body: some View {
        GeometryReader { area in
            let radius = Self.reach(area.size)
            Circle().fill(ShaderLibrary.bundle(.module).turnedDisc(.boundingRect, .float(flight.isPressed ? 1 : 0)))
                .overlay { KitPhaseSign(flight: flight, scale: 0.34) }
                .frame(width: radius * 2, height: radius * 2)
                .frame(width: area.size.width, height: area.size.height)
        }
        .contentShape(.rect)
    }
}

/// One sheet of dark titanium with a horizon behind the button. The voice runs along it.
struct TitaniumHorizon: View {
    let flight: Flight
    let stage: CGRect
    @Environment(\.colors) private var colors

    var body: some View {
        GeometryReader { area in
            let light = colors.light(in: flight.phase)
            Rectangle().fill(ShaderLibrary.bundle(.module).titanium(.boundingRect, .color(colors.card), .color(light), .float(stage.midY / area.size.height)))
            Rectangle().fill(ShaderLibrary.bundle(.module).horizon(.boundingRect, .float(stage.midY), .float(flight.time), .float(flight.level), .color(light)))
        }
    }
}
