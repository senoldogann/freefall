import SwiftUI

public extension Look {
    /// Kadife siyah, yanardöner bir ipek şerit.
    static let silk = Look(
        id: "silk",
        name: "Siber İpek",
        motto: "Kadife siyah, yanardöner bir ipek şerit.",
        palette: KitPalette.night(ground: 0x07070A, page: 0x0C0C12, card: 0x16161E, signal: 0x34D399, signalText: 0xA7F3D0, alert: .amber, deep: 0x047857, onDeep: 0xFFFFFF, onSignal: 0x07070A),
        type: .kit(display: .soft),
        corners: Corners(style: .smooth, chip: 16, button: 20, control: 22, card: 24, island: 14),
        motion: .kit(),
        glyphs: .lucide,
        surface: .clearGlass,
        titleBar: .own,
        scheme: .dark,
        drawing: SilkDrawing.self
    )
}

enum SilkDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { SilkStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { Rectangle().fill(.ground) }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: false) }
    static func home(_ parts: HomeParts) -> some View { KitHome(parts: parts, plan: KitPlan(order: [.stage, .words, .keys], alignment: .leading, share: 0.46, keys: .bare, ideas: nil, margin: 20, calm: 0.86)) { SilkCloth(flight: $0, stage: $1) } }
}
