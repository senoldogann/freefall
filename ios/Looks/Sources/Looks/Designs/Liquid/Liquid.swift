import SwiftUI

public extension Look {
    /// Havada duran kalın bir cam mercek, ses halkalarıyla.
    static let liquid = Look(
        id: "liquid",
        name: "Sıvı Cam",
        motto: "Havada duran kalın bir cam mercek, ses halkalarıyla.",
        palette: KitPalette.paper(ground: 0xE8EEF6, page: 0xF3F6FB, card: 0xFFFFFF, signal: 0x3D6F9C, signalText: 0x24557C, glow: 0x9CC9F5, alert: .red, deep: 0x24557C),
        type: .kit(display: .soft),
        corners: Corners(style: .smooth, chip: 18, button: 22, control: 24, card: 28, island: 16),
        motion: .kit(),
        glyphs: .phosphor,
        surface: .glass,
        titleBar: .own,
        scheme: nil,
        drawing: LiquidDrawing.self
    )
}

enum LiquidDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { LiquidStage(flight: flight) }
    /// Under the air that `LiquidAir` draws.
    static func backdrop(_ flight: Flight) -> some View { Rectangle().fill(.ground) }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: true) }
    static func home(_ parts: HomeParts) -> some View { KitHome(parts: parts, plan: KitPlan(order: [.stage, .words, .ideas], alignment: .center, share: 0.42, keys: nil, ideas: .strip, margin: 20, calm: 0.62)) { LiquidAir(flight: $0, stage: $1) } }
}
