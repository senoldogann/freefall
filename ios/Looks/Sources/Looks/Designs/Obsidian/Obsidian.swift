import SwiftUI

public extension Look {
    /// Siyah camda mor ve camgöbeği bir ses şeridi.
    static let obsidian = Look(
        id: "obsidian",
        name: "Obsidyen Çekirdek",
        motto: "Siyah camda mor ve camgöbeği bir ses şeridi.",
        palette: KitPalette.night(ground: 0x050507, page: 0x0B0B10, card: 0x14141C, signal: 0xC084FC, signalText: 0xE9D5FF, alert: .amber, deep: 0x7C3AED, onDeep: 0xFFFFFF, onSignal: 0x1A1028),
        type: .kit(display: .wide),
        corners: Corners(style: .smooth, chip: 16, button: 18, control: 22, card: 24, island: 15),
        motion: .kit(),
        glyphs: .lucide,
        surface: .clearGlass,
        titleBar: .own,
        scheme: .dark,
        drawing: ObsidianDrawing.self
    )
}

enum ObsidianDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { ObsidianStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { Rectangle().fill(.ground) }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: false) }
    static func home(_ parts: HomeParts) -> some View { KitHome(parts: parts, plan: KitPlan(order: [.stage, .words, .ideas], alignment: .center, share: 0.42, keys: nil, ideas: .strip, margin: 20, calm: 0)) }
}
