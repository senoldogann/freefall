import SwiftUI

/// A map of the deep sea. The voice throws a stone into it.
struct KineticStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        KitLight(
            shader: ShaderLibrary.bundle(.module).contours(.boundingRect, .float(flight.time), .float(flight.level), .color(colors.signal), .color(colors.ink)),
            beyond: EdgeInsets(top: 160, leading: 20, bottom: 30, trailing: 20)
        )
        .overlay { KitTalk(flight: flight) }
        .contentShape(.rect)
    }
}
