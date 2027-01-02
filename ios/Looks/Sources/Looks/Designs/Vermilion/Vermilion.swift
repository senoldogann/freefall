import SwiftUI

public extension Look {
    static let vermilion = Look(
        id: "vermilion",
        name: "Kızıl Güneş",
        motto: "Taş grisi kâğıt, tek bir kızıl güneş.",
        palette: KitPalette.paper(ground: 0xE8E4DC, page: 0xF3F0EA, card: 0xFFFcf7, signal: 0xC4342A, signalText: 0x9A241C, glow: 0xFF6F5E, alert: .amber, deep: 0x9A241C),
        type: .usual(reading: .sanFrancisco, display: .paper),
        corners: Corners(style: .round, chip: 8, button: 10, control: 12, card: 14, island: 12),
        motion: .kit,
        glyphs: .phosphor,
        surface: .solid,
        scheme: .light,
        drawing: VermilionDrawing.self
    )
}

enum VermilionDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { VermilionStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { VermilionBackdrop() }
    static var calm: Double { 0.4 }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: true) }
}
