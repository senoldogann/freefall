import SwiftUI

public extension Look {
    /// Dumanlı cam, kehribar bir vakum teli.
    static let lamp = Look(
        id: "lamp",
        name: "Kehribar Lamba",
        motto: "Dumanlı cam, kehribar bir vakum teli.",
        palette: KitPalette.night(ground: 0x1A140E, page: 0x14100C, card: 0x2A2118, signal: 0xF0B429, signalText: 0xF6D48A, alert: .red, deep: 0xC9840A, onDeep: 0x1A140E, onSignal: 0x1A140E),
        type: .kit(display: .paper),
        corners: Corners(style: .round, chip: 18, button: 24, control: 26, card: 28, island: 16),
        motion: .kit(),
        glyphs: .phosphor,
        surface: .glass,
        titleBar: .own,
        scheme: .dark,
        drawing: LampDrawing.self
    )
}

enum LampDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { LampStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { Rectangle().fill(.ground) }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: false) }
    static func home(_ parts: HomeParts) -> some View { KitHome(parts: parts, plan: KitPlan(order: [.stage, .words, .keys], alignment: .center, share: 0.46, keys: .dock, ideas: nil, margin: 20, calm: 0.4)) }
}
