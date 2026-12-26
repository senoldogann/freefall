import SwiftUI

/// The summit of the map.
struct KineticStage: View {
    let flight: Flight
    static let reach = KitReach(share: 0.24, most: 72)

    var body: some View { KitEye(flight: flight, reach: Self.reach) }
}

/// A map of the deep sea around it. The voice throws a stone into it.
struct KineticMap: View {
    let flight: Flight
    let stage: CGRect
    @Environment(\.colors) private var colors

    var body: some View {
        Rectangle().fill(
            ShaderLibrary.bundle(.module).contours(
                .boundingRect, .float2(stage.midX, stage.midY), .float(KineticStage.reach(stage.size)), .float(flight.time), .float(flight.level),
                .color(colors.light(in: flight.phase)), .color(colors.ink), .color(colors.ground)
            )
        )
    }
}
