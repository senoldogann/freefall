import SwiftUI

public extension Look {
    /// Kehribar ışık dalgası, ince bir işaret yuvası.
    static let glow = Look(
        id: "glow",
        name: "Saf Işık",
        motto: "Kehribar ışık dalgası, ince bir işaret yuvası.",
        palette: KitPalette.night(ground: 0x120E0A, page: 0x1A140E, card: 0x241C14, signal: 0xF5C16C, signalText: 0xF8D9A0, alert: .red, deep: 0xC4842A, onDeep: 0x120E0A, onSignal: 0x120E0A),
        type: .kit(display: .newYork),
        corners: Corners(style: .smooth, chip: 18, button: 22, control: 26, card: 28, island: 16),
        motion: .kit(),
        glyphs: .lucide,
        surface: .clearGlass,
        titleBar: .own,
        scheme: .dark,
        drawing: GlowDrawing.self
    )
}

enum GlowDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { GlowStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { Rectangle().fill(.ground) }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: false) }
    static func home(_ parts: HomeParts) -> some View { KitHome(parts: parts, plan: KitPlan(order: [.words, .stage, .keys], alignment: .center, share: 0.42, keys: .bare, ideas: nil, margin: 20, calm: 0.5)) { GlowThreads(flight: $0, stage: $1) } }
}
