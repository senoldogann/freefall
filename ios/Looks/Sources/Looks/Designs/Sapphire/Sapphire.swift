import SwiftUI

public extension Look {
    /// Gece mavisi kadran, buz mavisi bir ses yayı.
    static let sapphire = Look(
        id: "sapphire",
        name: "Safir Mekanizma",
        motto: "Gece mavisi kadran, buz mavisi bir ses yayı.",
        palette: KitPalette.night(ground: 0x071428, page: 0x0A1B33, card: 0x10243F, signal: 0x7DD3FC, signalText: 0xBAE6FD, alert: .amber, deep: 0x0369A1, onDeep: 0xFFFFFF, onSignal: 0x071428),
        type: .kit(display: .rounded),
        corners: Corners(style: .round, chip: 16, button: 20, control: 22, card: 26, island: 16),
        motion: .kit(),
        glyphs: .lucide,
        surface: .glass,
        titleBar: .own,
        scheme: .dark,
        drawing: SapphireDrawing.self
    )
}

enum SapphireDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { SapphireStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { Rectangle().fill(.ground) }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: true) }
    static func home(_ parts: HomeParts) -> some View { KitHome(parts: parts, plan: KitPlan(order: [.stage, .words, .ideas], alignment: .center, share: 0.44, keys: nil, ideas: .strip, margin: 20, calm: 0)) }
}
