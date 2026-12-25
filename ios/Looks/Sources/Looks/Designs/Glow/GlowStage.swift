import SwiftUI

/// The nest that the light leaves free, with nothing in it but the sign.
struct GlowStage: View {
    let flight: Flight
    static let reach = KitReach(share: 0.24, most: 82)

    var body: some View { KitEye(flight: flight, reach: Self.reach, sign: 0.62) }
}

/// Threads of light that run across the whole screen and open around the sign.
struct GlowThreads: View {
    let flight: Flight
    let stage: CGRect
    @Environment(\.colors) private var colors

    var body: some View {
        Rectangle().fill(
            ShaderLibrary.bundle(.module).pureLight(
                .boundingRect, .float2(stage.midX, stage.midY), .float(GlowStage.reach(stage.size)), .float(flight.time), .float(flight.level),
                .color(colors.light(in: flight.phase)), .color(Shade(0xFFF4DC, opacity: 1).color), .color(colors.ground)
            )
        )
    }
}
