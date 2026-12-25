import SwiftUI

/// A mandala that was strewn grain by grain. The voice makes the plate tremble on which it lies.
struct SandStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        GeometryReader { area in
            KitLight(shader: ShaderLibrary.bundle(.module).sand(.boundingRect, .float(min(area.size.width * 0.44, area.size.height * 0.53)), .float(flight.time), .float(flight.level), .float(flight.phase == .working ? 1 : 0), .color(colors.light(in: flight.phase))))
                .overlay { KitPhaseSign(flight: flight, scale: 0.13) }
        }
        .contentShape(.circle)
    }
}
