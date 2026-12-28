import SwiftUI

public extension Look {
    /// Buzlu beyaz kapsül, içeride yanan bir halka.
    static let capsule = Look(
        id: "capsule",
        name: "Kapsül",
        motto: "Buzlu beyaz kapsül, içeride yanan bir halka.",
        palette: KitPalette.paper(ground: 0xF4F5F7, page: 0xFFFFFF, card: 0xFFFFFF, signal: 0xB4531A, signalText: 0x8A3E12, glow: 0xFF9A5C, alert: .red, deep: 0x8A3E12),
        type: .kit(display: .rounded),
        corners: Corners(style: .round, chip: 20, button: 26, control: 28, card: 32, island: 16),
        motion: .kit(),
        glyphs: .phosphor,
        surface: .glass,
        titleBar: .own,
        scheme: .light,
        drawing: CapsuleDrawing.self
    )
}

enum CapsuleDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { CapsuleStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { Rectangle().fill(.ground) }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: false) }
    static func home(_ parts: HomeParts) -> some View { KitHome(parts: parts, plan: KitPlan(order: [.stage, .words, .keys], alignment: .center, share: 0.42, keys: .dock, ideas: nil, margin: 20, calm: 0)) }
}
