import SwiftUI

/// The moon over the lake.
struct AuroraStage: View {
    let flight: Flight
    static let reach = KitReach(share: 0.19, most: 76)
    @Environment(\.colors) private var colors

    var body: some View {
        GeometryReader { area in
            let radius = Self.reach(area.size)
            Rectangle()
                .fill(ShaderLibrary.bundle(.module).moonDisc(.boundingRect, .float(flight.level), .color(Self.pale(in: flight.phase, colors))))
                .overlay { KitPhaseSign(flight: flight, scale: 0.40, ink: .onSignal) }
                .frame(width: radius * 2, height: radius * 2)
                .scaleEffect(flight.isPressed ? 0.95 : 1)
                .frame(width: area.size.width, height: area.size.height)
        }
        .contentShape(.rect)
    }

    fileprivate static func pale(in phase: Phase, _ colors: Colors) -> Color { phase == .failed ? colors.alert : Shade(0xEAFBF3, opacity: 1).color }
}

/// The light of the north around it. It flares up while the owner speaks.
struct AuroraSky: View {
    let flight: Flight
    let stage: CGRect
    @Environment(\.colors) private var colors

    var body: some View {
        Rectangle().fill(ShaderLibrary.bundle(.module).northernLight(
            .boundingRect, .float2(stage.midX, stage.midY), .float(AuroraStage.reach(stage.size)), .float(AuroraBackdrop.shore), .float(flight.time), .float(flight.level),
            .color(AuroraStage.pale(in: flight.phase, colors))
        ))
    }
}
