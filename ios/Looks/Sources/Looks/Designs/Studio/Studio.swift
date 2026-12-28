import SwiftUI

public extension Look {
    /// Ceviz, pirinç ızgara ve sıcak bir VU çubuğu.
    static let studio = Look(
        id: "studio",
        name: "Akustik Stüdyo",
        motto: "Ceviz, pirinç ızgara ve sıcak bir VU çubuğu.",
        palette: KitPalette.night(ground: 0x2A1C14, page: 0x23170F, card: 0x3A281C, signal: 0xE0B15A, signalText: 0xF0D19A, alert: .red, deep: 0xB8862F, onDeep: 0x2A1C14, onSignal: 0x2A1C14),
        type: .kit(display: .paper),
        corners: Corners(style: .smooth, chip: 10, button: 12, control: 14, card: 16, island: 12),
        motion: .kit(),
        glyphs: .phosphor,
        surface: .solid,
        titleBar: .own,
        scheme: .dark,
        drawing: StudioDrawing.self
    )
}

enum StudioDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { StudioStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { StudioBackdrop() }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: true) }
    static func home(_ parts: HomeParts) -> some View { KitHome(parts: parts, plan: KitPlan(order: [.stage, .words, .ideas], alignment: .leading, share: 0.4, keys: nil, ideas: .cards, margin: 20, calm: 0)) }
}
