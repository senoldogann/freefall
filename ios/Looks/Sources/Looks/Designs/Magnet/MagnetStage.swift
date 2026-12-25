import SwiftUI

/// One large tile in a wall of small ones. It goes in under the finger.
struct MagnetStage: View {
    let flight: Flight
    static let reach = KitReach(share: 0.40, most: 112)
    fileprivate static let clay = Shade(0x2E3138, opacity: 1).color
    @Environment(\.colors) private var colors

    var body: some View {
        GeometryReader { area in
            let size = Self.reach(area.size)
            Rectangle()
                .fill(ShaderLibrary.bundle(.module).tileKey(
                    .boundingRect, .float(flight.time), .float(flight.level), .float(flight.isPressed ? 1 : 0), .color(Self.clay), .color(colors.light(in: flight.phase))
                ))
                .overlay { KitPhaseSign(flight: flight, scale: 0.27).offset(y: -size * 0.40) }
                .frame(width: size * 2, height: size * 2)
                .scaleEffect(flight.isPressed ? 0.985 : 1)
                .frame(width: area.size.width, height: area.size.height)
        }
        .contentShape(.rect)
    }
}

/// The wall around it, on a magnet. The voice lifts the tiles, and a thread of silver runs over them.
struct MagnetWall: View {
    let flight: Flight
    let stage: CGRect
    @Environment(\.colors) private var colors

    var body: some View {
        Rectangle().fill(ShaderLibrary.bundle(.module).tileWall(
            .boundingRect, .float2(stage.midX, stage.midY), .float(MagnetStage.reach(stage.size)), .float(flight.time), .float(flight.level),
            .color(MagnetStage.clay), .color(colors.light(in: flight.phase)), .color(colors.ground)
        ))
    }
}
