import SwiftUI

public extension Look {
    static let liquid = Look(
        id: "liquid",
        name: "Sıvı Cam",
        motto: "Havada duran kalın bir cam mercek, ses halkalarıyla.",
        palette: KitPalette.paper(ground: 0xE8EEF6, page: 0xF3F6FB, card: 0xFFFFFF, signal: 0x3D6F9C, signalText: 0x24557C, glow: 0x9CC9F5, alert: .red, deep: 0x24557C),
        type: .usual(reading: .sanFrancisco, display: .soft),
        corners: Corners(style: .smooth, chip: 18, button: 22, control: 24, card: 28, island: 16),
        motion: .kit,
        glyphs: .phosphor,
        surface: .glass,
        scheme: nil,
        drawing: LiquidDrawing.self
    )
}

enum LiquidDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { LiquidStage(flight: flight) }
    /// Under the air that `LiquidAir` draws.
    static func backdrop(_ flight: Flight) -> some View { Rectangle().fill(.ground) }
    static func aura(_ flight: Flight, around stage: CGRect) -> some View { LiquidAir(flight: flight, stage: stage) }
    static var calm: Double { 0.62 }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: true) }
}
