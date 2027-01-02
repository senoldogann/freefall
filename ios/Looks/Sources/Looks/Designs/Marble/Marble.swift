import SwiftUI

public extension Look {
    static let marble = Look(
        id: "marble",
        name: "Mermer Sessizlik",
        motto: "Damarlı mermer, oyulmuş bir ses oluğu.",
        palette: KitPalette.paper(ground: 0xF2F0EC, page: 0xF7F6F3, card: 0xFFFFFF, signal: 0x5C6168, signalText: 0x3A3E44, glow: 0xD9C7A0, alert: .red, deep: 0x3A3E44),
        type: .usual(reading: .sanFrancisco, display: .newYork),
        corners: Corners(style: .smooth, chip: 12, button: 14, control: 16, card: 18, island: 12),
        motion: .kit,
        glyphs: .lucide,
        surface: .solid,
        scheme: .light,
        drawing: MarbleDrawing.self
    )
}

enum MarbleDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { MarbleStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { MarbleBackdrop() }
    static var calm: Double { 0.8 }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: true) }
}
