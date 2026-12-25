import SwiftUI

public extension Look {
    /// Lavanta cam, katmanlı bir ses torusu.
    static let hologram = Look(
        id: "hologram",
        name: "Hologram",
        motto: "Lavanta cam, katmanlı bir ses torusu.",
        palette: KitPalette.paper(ground: 0xE8E4F2, page: 0xF4F1FA, card: 0xFFFFFF, signal: 0x7C6BB0, signalText: 0x56467F, deep: 0x56467F),
        type: .kit(display: .soft),
        corners: Corners(style: .smooth, chip: 18, button: 22, control: 24, card: 28, island: 16),
        motion: .kit(),
        glyphs: .lucide,
        surface: .clearGlass,
        titleBar: .own,
        scheme: nil,
        drawing: HologramDrawing.self
    )
}

enum HologramDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { HologramStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { HologramBackdrop() }
    static func badge(_ flight: Flight) -> some View { HologramBadge(flight: flight) }
    static func home(_ parts: HomeParts) -> some View { KitHome(parts: parts, layout: .dock, past: .history) }
}
