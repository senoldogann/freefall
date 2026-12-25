import SwiftUI

/// Waves cut out of coloured paper. The louder the owner speaks, the higher they go.
struct ThumbStage: View {
    let flight: Flight

    var body: some View {
        KitLight(
            shader: ShaderLibrary.bundle(.module).cutPaper(.boundingRect, .float(flight.time), .float(flight.level), .color(Shade(0xC8361F, opacity: 1).color), .color(Shade(0xFBD3C0, opacity: 1).color)),
            beyond: EdgeInsets(top: 130, leading: 20, bottom: 30, trailing: 20)
        )
        .overlay { KitTalk(flight: flight) }
        .contentShape(.rect)
    }
}
