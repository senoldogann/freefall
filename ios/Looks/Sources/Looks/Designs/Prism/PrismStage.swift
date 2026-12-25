import SwiftUI

/// A prism that hangs on a white wall, left of the middle, so that its colours have room.
struct PrismStage: View {
    let flight: Flight
    static let reach = KitReach(share: 0.52, most: 188)
    static let aside: CGFloat = -46
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        GeometryReader { area in
            let radius = Self.reach(area.size)
            Rectangle()
                .fill(ShaderLibrary.bundle(.module).prism(.boundingRect, .float(radius), .float(flight.time), .float(flight.level), .float(scheme == .dark ? 1 : 0)))
                .overlay { KitPhaseSign(flight: flight, scale: 0.17).offset(y: radius * 0.17) }
                .frame(width: radius * 2.1, height: radius * 1.9)
                .scaleEffect(flight.isPressed ? 0.97 : 1)
                .position(x: area.size.width / 2 + Self.aside, y: area.size.height / 2)
        }
        .contentShape(.rect)
    }
}

/// What the owner says goes in white and comes out over the wall in all colours.
struct PrismLight: View {
    let flight: Flight
    let stage: CGRect
    @Environment(\.colors) private var colors
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        Rectangle().fill(ShaderLibrary.bundle(.module).prismLight(
            .boundingRect, .float2(stage.midX + PrismStage.aside, stage.midY), .float(PrismStage.reach(stage.size)), .float(flight.time), .float(flight.level), .color(colors.ground), .float(scheme == .dark ? 1 : 0)
        ))
    }
}
