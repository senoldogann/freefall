import SwiftUI

public extension Look {
    /// Kutup alacakaranlığı, nefes alan bir ışık.
    static let aurora = Look(
        id: "aurora",
        name: "Kuzey Işığı",
        motto: "Kutup alacakaranlığı, nefes alan bir ışık.",
        palette: KitPalette.night(ground: 0x0B1A24, page: 0x0E2230, card: 0x143044, signal: 0x5EEAD4, signalText: 0x99F6E4, alert: .amber, deep: 0x0F766E, onDeep: 0xFFFFFF, onSignal: 0x0B1A24),
        type: .kit(display: .soft),
        corners: Corners(style: .smooth, chip: 18, button: 22, control: 24, card: 28, island: 16),
        motion: .kit(),
        glyphs: .phosphor,
        surface: .clearGlass,
        titleBar: .own,
        scheme: .dark,
        drawing: AuroraDrawing.self
    )
}

enum AuroraDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { AuroraStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { AuroraBackdrop() }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: true) }
    static func home(_ parts: HomeParts) -> some View { KitHome(parts: parts, plan: KitPlan(order: [.stage, .words, .ideas], alignment: .center, share: 0.46, keys: nil, ideas: .strip, margin: 20, calm: 0.85)) { AuroraSky(flight: $0, stage: $1) } }
}
