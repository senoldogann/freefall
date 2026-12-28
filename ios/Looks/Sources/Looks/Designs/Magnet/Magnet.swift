import SwiftUI

public extension Look {
    /// Koyu seramik, gümüş dalga ve mıknatıs karolar.
    static let tiles = Look(
        id: "tiles",
        name: "Manyetik Karolar",
        motto: "Koyu seramik, gümüş dalga ve mıknatıs karolar.",
        palette: KitPalette.night(ground: 0x17181B, page: 0x141518, card: 0x24262B, signal: 0xE8ECF1, signalText: 0xF4F6F8, alert: .amber, deep: 0x9AA3AE, onDeep: 0x17181B, onSignal: 0x17181B),
        type: .kit(display: .grotesk),
        corners: Corners(style: .smooth, chip: 14, button: 16, control: 18, card: 20, island: 14),
        motion: .kit(),
        glyphs: .phosphor,
        surface: .solid,
        titleBar: .own,
        scheme: .dark,
        drawing: MagnetDrawing.self
    )
}

enum MagnetDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { MagnetStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { Rectangle().fill(.ground) }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: false) }
    static func home(_ parts: HomeParts) -> some View { KitHome(parts: parts, plan: KitPlan(order: [.stage, .words, .keys], alignment: .leading, share: 0.46, keys: .wall, ideas: nil, margin: 16, calm: 0.45)) { MagnetWall(flight: $0, stage: $1) } }
}
