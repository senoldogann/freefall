import SwiftUI

public extension Look {
    /// Fildişi kâğıt, büyük siyah harfler, ince bir dalga.
    static let editorial = Look(
        id: "editorial",
        name: "Editoryal",
        motto: "Fildişi kâğıt, büyük siyah harfler, ince bir dalga.",
        palette: KitPalette.paper(ground: 0xF7F1E6, page: 0xFBF7F0, card: 0xFFFDF8, signal: 0x1A1A1A, signalText: 0x1A1A1A, glow: 0xF7F1E6, alert: .red, deep: 0x1A1A1A, onDeep: 0xFFFFFF, onSignal: 0xFFFFFF),
        type: .kit(display: .poster),
        corners: Corners(style: .cut, chip: 4, button: 4, control: 4, card: 4, island: 8),
        motion: .kit(),
        glyphs: .lucide,
        surface: .solid,
        titleBar: .own,
        scheme: .light,
        drawing: EditorialDrawing.self
    )
}

enum EditorialDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { EditorialStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { EditorialBackdrop() }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: false) }
    static func home(_ parts: HomeParts) -> some View { KitHome(parts: parts, plan: KitPlan(order: [.stage, .words, .ideas], alignment: .leading, share: 0.4, keys: nil, ideas: .lines, margin: 24, calm: 0)) }
}
