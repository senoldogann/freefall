import SwiftUI

public extension Look {
    static let titanium = Look(
        id: "titanium",
        name: "Titanyum Ufuk",
        motto: "Koyu titanyumda kehribar bir ses ufku.",
        palette: KitPalette.night(ground: 0x1A1C1F, page: 0x141618, card: 0x24272C, signal: 0xF0B429, signalText: 0xF6D48A, alert: .red, deep: 0xC9840A, onDeep: 0x1A1C1F, onSignal: 0x1A1C1F),
        type: .usual(reading: .sanFrancisco, display: .cockpit),
        corners: Corners(style: .smooth, chip: 12, button: 14, control: 16, card: 18, island: 12),
        motion: .kit,
        glyphs: .phosphor,
        surface: .solid,
        scheme: .dark,
        drawing: TitaniumDrawing.self
    )
}

enum TitaniumDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { TitaniumStage(flight: flight) }
    /// Under the metal that `TitaniumHorizon` draws.
    static func backdrop(_ flight: Flight) -> some View { Rectangle().fill(.ground) }
    static func aura(_ flight: Flight, around stage: CGRect) -> some View { TitaniumHorizon(flight: flight, stage: stage) }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: true) }
}
