import SwiftUI

/// A wall of tiles that hang on a magnet. The voice lifts them, and a thread of silver runs over them.
struct MagnetStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        KitLight(
            shader: ShaderLibrary.bundle(.module).tiles(.boundingRect, .float(flight.time), .float(flight.level), .color(Shade(0x2B2E34, opacity: 1).color), .color(colors.signal)),
            beyond: EdgeInsets(top: 60, leading: 16, bottom: 34, trailing: 16)
        )
        .overlay { KitTalk(flight: flight) }
        .contentShape(.rect)
    }
}
