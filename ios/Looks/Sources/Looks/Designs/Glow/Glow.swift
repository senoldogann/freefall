import SwiftUI

public extension Look {
    static let glow = Look(
        id: "glow",
        name: "Saf Işık",
        motto: "Kehribar ışık dalgası, ince bir işaret yuvası.",
        palette: KitPalette.night(ground: 0x120E0A, page: 0x1A140E, card: 0x241C14, signal: 0xF5C16C, signalText: 0xF8D9A0, alert: .red, deep: 0xC4842A, onDeep: 0x120E0A, onSignal: 0x120E0A),
        type: .usual(reading: .sanFrancisco, display: .newYork),
        corners: Corners(style: .smooth, chip: 18, button: 22, control: 26, card: 28, island: 16),
        motion: .kit,
        glyphs: .lucide,
        surface: .clearGlass,
        scheme: .dark,
        drawing: GlowDrawing.self
    )
}

enum GlowDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { GlowStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { Rectangle().fill(.ground) }
    static func aura(_ flight: Flight, around stage: CGRect) -> some View { GlowThreads(flight: flight, stage: stage) }
    static var calm: Double { 0.5 }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: false) }
}
