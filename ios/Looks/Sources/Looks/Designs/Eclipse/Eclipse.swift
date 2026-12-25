import SwiftUI

public extension Look {
    /// Tam tutulma, platin bir taç halkası.
    static let eclipse = Look(
        id: "eclipse",
        name: "Güneş Tutulması",
        motto: "Tam tutulma, platin bir taç halkası.",
        palette: KitPalette.night(ground: 0x050506, page: 0x0A0A0C, card: 0x141416, signal: 0xF5E6C8, signalText: 0xF8EFD9, alert: .red, deep: 0xC4B08A, onDeep: 0x050506, onSignal: 0x050506),
        type: .kit(display: .wide),
        corners: Corners(style: .round, chip: 16, button: 22, control: 24, card: 26, island: 16),
        motion: .kit(),
        glyphs: .lucide,
        surface: .solid,
        titleBar: .own,
        scheme: .dark,
        drawing: EclipseDrawing.self
    )
}

enum EclipseDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { EclipseStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { EclipseBackdrop() }
    static func badge(_ flight: Flight) -> some View { EclipseBadge(flight: flight) }
    static func home(_ parts: HomeParts) -> some View { KitHome(parts: parts, plan: KitPlan(order: [.stage, .words, .keys, .past], alignment: .center, share: 0.44, keys: .bare, past: .history, margin: 20, calm: 0.5)) }
}
