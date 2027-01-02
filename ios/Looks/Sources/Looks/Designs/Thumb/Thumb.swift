import SwiftUI

public extension Look {
    static let thumb = Look(
        id: "thumb",
        name: "Başparmak Yayı",
        motto: "Fildişi dalgalar, başparmak yayında işaretler.",
        palette: KitPalette.paper(ground: 0xFBF6EE, page: 0xFFF9F2, card: 0xFFFFFF, signal: 0xC2412D, signalText: 0x9A2A1C, glow: 0xFF8A73, alert: .amber, deep: 0x9A2A1C, onDeep: 0xFFFFFF, onSignal: 0xFFFFFF),
        type: .usual(reading: .sanFrancisco, display: .soft),
        corners: Corners(style: .round, chip: 20, button: 26, control: 28, card: 30, island: 16),
        motion: .kit,
        glyphs: .phosphor,
        surface: .solid,
        scheme: .light,
        drawing: ThumbDrawing.self
    )
}

enum ThumbDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { ThumbStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { ThumbBackdrop() }
    static func aura(_ flight: Flight, around stage: CGRect) -> some View { ThumbPaper(flight: flight, stage: stage) }
    static var calm: Double { 0.85 }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: true) }
}
