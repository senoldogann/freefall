import SwiftUI

/// The eye of the cloth, under clear glass.
struct SilkStage: View {
    let flight: Flight
    static let reach = KitReach(share: 0.19, most: 74)

    var body: some View {
        GeometryReader { area in KitTalk(flight: flight, size: Self.reach(area.size) * 1.42).frame(width: area.size.width, height: area.size.height) }.contentShape(.rect)
    }
}

/// Silk that winds around the button in front of black velvet, in another colour with every fold.
struct SilkCloth: View {
    let flight: Flight
    let stage: CGRect
    @Environment(\.colors) private var colors

    var body: some View {
        Rectangle().fill(ShaderLibrary.bundle(.module).silk(.boundingRect, .float2(stage.midX, stage.midY), .float(SilkStage.reach(stage.size)), .float(flight.time), .float(flight.level), .color(colors.ground)))
    }
}
