import SwiftUI

public extension Look {
    static let tiles = Look(
        id: "tiles",
        name: "Manyetik Karolar",
        motto: "Koyu seramik, gümüş dalga ve mıknatıs karolar.",
        palette: KitPalette.night(ground: 0x17181B, page: 0x141518, card: 0x24262B, signal: 0xE8ECF1, signalText: 0xF4F6F8, alert: .amber, deep: 0x9AA3AE, onDeep: 0x17181B, onSignal: 0x17181B),
        type: .usual(reading: .sanFrancisco, display: .grotesk),
        corners: Corners(style: .smooth, chip: 14, button: 16, control: 18, card: 20, island: 14),
        motion: .kit,
        glyphs: .phosphor,
        surface: .solid,
        scheme: .dark,
        drawing: MagnetDrawing.self
    )
}

enum MagnetDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { MagnetStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { Rectangle().fill(.ground) }
    static func aura(_ flight: Flight, around stage: CGRect) -> some View { MagnetWall(flight: flight, stage: stage) }
    static var calm: Double { 0.45 }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: false) }
}
