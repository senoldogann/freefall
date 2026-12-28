import SwiftUI

public extension Look {
    /// Koyu titanyum, dalga formu ve kare tuşlar.
    static let strip = Look(
        id: "strip",
        name: "Mekanik Şerit",
        motto: "Koyu titanyum, dalga formu ve kare tuşlar.",
        palette: KitPalette.night(ground: 0x1C1E22, page: 0x181A1E, card: 0x2A2D33, signal: 0xFF6A1A, signalText: 0xFFB086, alert: .amber, deep: 0xC2410C, onDeep: 0xFFFFFF, onSignal: 0x1C1E22),
        type: .kit(display: .mono),
        corners: Corners(style: .cut, chip: 6, button: 6, control: 8, card: 8, island: 10),
        motion: .kit(),
        glyphs: .phosphor,
        surface: .solid,
        titleBar: .own,
        scheme: .dark,
        drawing: StripDrawing.self
    )
}

enum StripDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { StripStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { StripBackdrop() }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: false) }
    static func home(_ parts: HomeParts) -> some View { KitHome(parts: parts, plan: KitPlan(order: [.stage, .words, .keys], alignment: .leading, share: 0.32, keys: .squares, ideas: nil, margin: 16, calm: 0)) }
}
