import SwiftUI

public extension Look {
    /// Grafit zeminde ayna gibi sıvı cıva çekirdeği.
    static let mercury = Look(
        id: "mercury",
        name: "Sıvı Cıva",
        motto: "Grafit zeminde ayna gibi sıvı cıva çekirdeği.",
        palette: KitPalette.night(ground: 0x16181C, page: 0x121418, card: 0x22262C, signal: 0xD6Dbe3, signalText: 0xE8EDF4, alert: .amber, deep: 0x8B939E, onDeep: 0x16181C, onSignal: 0x16181C),
        type: .kit(display: .wide),
        corners: Corners(style: .smooth, chip: 18, button: 22, control: 24, card: 28, island: 16),
        motion: .kit(),
        glyphs: .phosphor,
        surface: .glass,
        titleBar: .own,
        scheme: .dark,
        drawing: MercuryDrawing.self
    )
}

enum MercuryDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { MercuryStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { MercuryBackdrop() }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: false) }
    static func home(_ parts: HomeParts) -> some View { KitHome(parts: parts, plan: KitPlan(order: [.stage, .words, .ideas], alignment: .leading, share: 0.44, keys: nil, ideas: .cards, margin: 20, calm: 0)) }
}
