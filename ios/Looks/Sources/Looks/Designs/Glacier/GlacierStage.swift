import SwiftUI

/// The place in the ice that is polished.
struct GlacierStage: View {
    let flight: Flight
    static let reach = KitReach(share: 0.24, most: 78)

    var body: some View { KitEye(flight: flight, reach: Self.reach) }
}

/// The wall of ice around it, in which rings of sound have frozen. The voice thaws them.
struct GlacierSlab: View {
    let flight: Flight
    let stage: CGRect
    @Environment(\.colors) private var colors
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        let isDark = scheme == .dark
        let (deep, light): (UInt32, UInt32) = flight.phase == .failed ? (isDark ? (0x5C1F1A, 0xC9695C) : (0xD98A7E, 0xFBE3DE)) : (isDark ? (0x0B3348, 0x4F9DBC) : (0x5CA9C9, 0xDDF2FA))
        Rectangle().fill(ShaderLibrary.bundle(.module).glacier(
            .boundingRect, .float2(stage.midX, stage.midY), .float(GlacierStage.reach(stage.size)), .float(flight.time), .float(flight.level),
            .color(colors.ground), .color(Shade(deep, opacity: 1).color), .color(Shade(light, opacity: 1).color), .float(isDark ? 1 : 0)
        ))
    }
}
