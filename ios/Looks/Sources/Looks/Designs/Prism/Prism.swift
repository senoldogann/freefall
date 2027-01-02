import SwiftUI

public extension Look {
    static let prism = Look(
        id: "prism",
        name: "Prizma",
        motto: "Beyaz galeride prizmadan kırılan ses ışığı.",
        palette: KitPalette.paper(ground: 0xF7F7F5, page: 0xFFFFFF, card: 0xFFFFFF, signal: 0x5B4B8A, signalText: 0x3F3266, glow: 0xC7B6FF, alert: .red, deep: 0x3F3266),
        type: .usual(reading: .sanFrancisco, display: .newYork),
        corners: Corners(style: .smooth, chip: 14, button: 16, control: 18, card: 20, island: 14),
        motion: .kit,
        glyphs: .lucide,
        surface: .clearGlass,
        scheme: .light,
        drawing: PrismDrawing.self
    )
}

enum PrismDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { PrismStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { Rectangle().fill(.ground) }
    static func aura(_ flight: Flight, around stage: CGRect) -> some View { PrismLight(flight: flight, stage: stage) }
    static var calm: Double { 0.72 }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: false) }
}
