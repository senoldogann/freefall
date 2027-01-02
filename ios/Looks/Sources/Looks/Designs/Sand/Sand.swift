import SwiftUI

public extension Look {
    static let sand = Look(
        id: "sand",
        name: "Kum Saati",
        motto: "Espresso zemin, altın kumdan bir mandala.",
        palette: KitPalette.night(ground: 0x2A1C14, page: 0x23170F, card: 0x3A281C, signal: 0xE0B15A, signalText: 0xF0D19A, alert: .red, deep: 0xB8862F, onDeep: 0x2A1C14, onSignal: 0x2A1C14),
        type: .usual(reading: .sanFrancisco, display: .paper),
        corners: Corners(style: .round, chip: 12, button: 16, control: 18, card: 20, island: 12),
        motion: .kit,
        glyphs: .phosphor,
        surface: .solid,
        scheme: .dark,
        drawing: SandDrawing.self
    )
}

enum SandDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { SandStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { Rectangle().fill(.ground) }
    static func aura(_ flight: Flight, around stage: CGRect) -> some View { SandMandala(flight: flight, stage: stage) }
    static var calm: Double { 0.92 }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: true) }
}
