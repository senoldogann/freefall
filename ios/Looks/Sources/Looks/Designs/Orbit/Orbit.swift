import SwiftUI

public extension Look {
    /// Gece boşluğunda yörüngede dört işaret.
    static let orbit = Look(
        id: "orbit",
        name: "Yörünge",
        motto: "Gece boşluğunda yörüngede dört işaret.",
        palette: KitPalette.night(ground: 0x0E141C, page: 0x121A24, card: 0x1A2430, signal: 0x93C5FD, signalText: 0xBFDBFE, alert: .amber, deep: 0x1D4ED8, onDeep: 0xFFFFFF, onSignal: 0x0E141C),
        type: .kit(display: .sanFrancisco),
        corners: Corners(style: .round, chip: 16, button: 22, control: 24, card: 26, island: 16),
        motion: .kit(),
        glyphs: .lucide,
        surface: .glass,
        titleBar: .own,
        scheme: .dark,
        drawing: OrbitDrawing.self
    )
}

enum OrbitDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { OrbitStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { OrbitBackdrop() }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: true) }
    static func home(_ parts: HomeParts) -> some View { KitHome(parts: parts, plan: KitPlan(order: [.stage, .words], alignment: .center, share: 0.46, keys: .orbit, ideas: nil, margin: 16, calm: 0)) }
}
