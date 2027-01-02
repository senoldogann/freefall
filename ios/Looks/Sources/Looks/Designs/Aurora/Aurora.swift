import SwiftUI

public extension Look {
    static let aurora = Look(
        id: "aurora",
        name: "Kuzey Işığı",
        motto: "Kutup alacakaranlığı, nefes alan bir ışık.",
        palette: KitPalette.night(ground: 0x0B1A24, page: 0x0E2230, card: 0x143044, signal: 0x5EEAD4, signalText: 0x99F6E4, alert: .amber, deep: 0x0F766E, onDeep: 0xFFFFFF, onSignal: 0x0B1A24),
        type: .usual(reading: .sanFrancisco, display: .soft),
        corners: Corners(style: .smooth, chip: 18, button: 22, control: 24, card: 28, island: 16),
        motion: .kit,
        glyphs: .phosphor,
        surface: .clearGlass,
        scheme: .dark,
        drawing: AuroraDrawing.self
    )
}

enum AuroraDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { AuroraStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { AuroraBackdrop() }
    static func aura(_ flight: Flight, around stage: CGRect) -> some View { AuroraSky(flight: flight, stage: stage) }
    static var calm: Double { 0.85 }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: true) }
}
