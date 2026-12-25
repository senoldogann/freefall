import SwiftUI

/// Sheets of light with dust floating in them.
struct GlowStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        KitLight(
            shader: ShaderLibrary.bundle(.module).pureLight(.boundingRect, .float(flight.time), .float(flight.level), .color(colors.signal), .color(Shade(0xFFF4DC, opacity: 1).color)),
            beyond: EdgeInsets(top: 90, leading: 30, bottom: 60, trailing: 30)
        )
        .overlay(alignment: .bottom) { KitTalk(flight: flight) }
        .contentShape(.rect)
    }
}
