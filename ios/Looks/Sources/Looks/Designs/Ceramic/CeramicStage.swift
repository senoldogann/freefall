import SwiftUI

/// A console of warm ceramic with one glazed button, which goes in under the finger.
struct CeramicStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        GeometryReader { area in
            KitLight(shader: ShaderLibrary.bundle(.module).ceramic(
                .boundingRect, .float(min(area.size.width * 0.38, area.size.height * 0.46)), .float(flight.time), .float(flight.level), .float(flight.isPressed ? 1 : 0),
                .color(scheme == .dark ? Shade(0x6B5440, opacity: 1).color : Shade(0xF4E8D4, opacity: 1).color), .color(Shade(0xE0561A, opacity: 1).color), .float(scheme == .dark ? 1 : 0)
            ))
            .overlay { KitPhaseSign(flight: flight, scale: 0.17, ink: .onSignal) }
        }
        .contentShape(.circle)
    }
}
