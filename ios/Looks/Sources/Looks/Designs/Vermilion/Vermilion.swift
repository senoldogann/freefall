import SwiftUI

public extension Look {
    /// Taş grisi kâğıt, tek bir kızıl güneş.
    static let vermilion = Look(
        id: "vermilion",
        name: "Kızıl Güneş",
        motto: "Taş grisi kâğıt, tek bir kızıl güneş.",
        palette: KitPalette.paper(ground: 0xE8E4DC, page: 0xF3F0EA, card: 0xFFFcf7, signal: 0xC4342A, signalText: 0x9A241C, glow: 0xFF6F5E, alert: .amber, deep: 0x9A241C),
        type: .kit(display: .paper),
        corners: Corners(style: .round, chip: 8, button: 10, control: 12, card: 14, island: 12),
        motion: .kit(),
        glyphs: .phosphor,
        surface: .solid,
        titleBar: .own,
        scheme: .light,
        drawing: VermilionDrawing.self
    )
}

enum VermilionDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { VermilionStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { VermilionBackdrop() }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: true) }
    static func home(_ parts: HomeParts) -> some View { KitHome(parts: parts, plan: KitPlan(order: [.stage, .words, .keys], alignment: .leading, share: 0.46, keys: .bare, ideas: nil, margin: 24, calm: 0.4)) }
}
