import SwiftUI

public extension Look {
    /// Lacivert zeminde kobalt kontur çizgileri.
    static let kinetic = Look(
        id: "kinetic",
        name: "Kinetik Dalga",
        motto: "Lacivert zeminde kobalt kontur çizgileri.",
        palette: KitPalette.night(ground: 0x071428, page: 0x0A1B33, card: 0x10243F, signal: 0x60A5FA, signalText: 0xBFDBFE, alert: .amber, deep: 0x1D4ED8, onDeep: 0xFFFFFF, onSignal: 0x071428),
        type: .kit(display: .wide),
        corners: Corners(style: .smooth, chip: 14, button: 16, control: 20, card: 22, island: 14),
        motion: .kit(),
        glyphs: .lucide,
        surface: .solid,
        titleBar: .own,
        scheme: .dark,
        drawing: KineticDrawing.self
    )
}

enum KineticDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { KineticStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { Rectangle().fill(.ground) }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: true) }
    static func home(_ parts: HomeParts) -> some View { KitHome(parts: parts, plan: KitPlan(order: [.stage, .words, .keys], alignment: .leading, share: 0.48, keys: .dock, ideas: nil, margin: 20, calm: 0.84)) { KineticMap(flight: $0, stage: $1) } }
}
