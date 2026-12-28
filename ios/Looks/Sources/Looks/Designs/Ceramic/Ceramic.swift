import SwiftUI

public extension Look {
    /// Sıcak seramik, turuncu bir mikrofon düğmesi.
    static let ceramic = Look(
        id: "ceramic",
        name: "Seramik Konsol",
        motto: "Sıcak seramik, turuncu bir mikrofon düğmesi.",
        palette: KitPalette.paper(ground: 0xEFE6D6, page: 0xF6F0E6, card: 0xFFF9F0, signal: 0xB84300, signalText: 0x8A3200, glow: 0xFF7A33, alert: .red, deep: 0xA33F00, onDeep: 0xFFFFFF, onSignal: 0xFFFFFF),
        type: .kit(display: .grotesk),
        corners: Corners(style: .round, chip: 10, button: 14, control: 16, card: 18, island: 12),
        motion: .kit(),
        glyphs: .phosphor,
        surface: .solid,
        titleBar: .own,
        scheme: nil,
        drawing: CeramicDrawing.self
    )
}

enum CeramicDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { CeramicStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { Rectangle().fill(.ground) }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: true) }
    static func home(_ parts: HomeParts) -> some View { KitHome(parts: parts, plan: KitPlan(order: [.words, .ideas, .stage], alignment: .leading, share: 0.36, keys: nil, ideas: .lines, margin: 24, calm: 0)) }
}
