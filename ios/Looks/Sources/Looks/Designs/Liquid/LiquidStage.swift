import SwiftUI

/// The sign in the lens.
struct LiquidStage: View {
    let flight: Flight
    static let reach = KitReach(share: 0.36, most: 146)

    var body: some View { KitEye(flight: flight, reach: Self.reach, sign: 0.50) }
}

/// A thick lens that hangs in air full of light. It turns upside down what is behind it: large soft colours, and the rings of sound that run
/// outward.
struct LiquidAir: View {
    let flight: Flight
    let stage: CGRect
    @Environment(\.colors) private var colors
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        let isDark = scheme == .dark
        let tone = { (day: UInt32, night: UInt32) in Shader.Argument.color(Shade(isDark ? night : day, opacity: 1).color) }
        Rectangle().fill(ShaderLibrary.bundle(.module).liquidLens(
            .boundingRect, .float2(stage.midX, stage.midY), .float(LiquidStage.reach(stage.size)), .float(flight.time), .float(flight.level),
            .color(colors.ground), tone(0x8FC4F4, 0x1B5FA8), flight.phase == .failed ? tone(0xFF9C8F, 0xE0473E) : tone(0xFFC2A1, 0xE0673E), tone(0xCDBDF6, 0x5B3FB0), .color(colors.light(in: flight.phase)), .float(isDark ? 1 : 0)
        ))
    }
}
