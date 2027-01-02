import SwiftUI

public extension Look {
    static let silk = Look(
        id: "silk",
        name: "Siber İpek",
        motto: "Kadife siyah, yanardöner bir ipek şerit.",
        palette: KitPalette.night(ground: 0x07070A, page: 0x0C0C12, card: 0x16161E, signal: 0x34D399, signalText: 0xA7F3D0, alert: .amber, deep: 0x047857, onDeep: 0xFFFFFF, onSignal: 0x07070A),
        type: .usual(reading: .sanFrancisco, display: .soft),
        corners: Corners(style: .smooth, chip: 16, button: 20, control: 22, card: 24, island: 14),
        motion: .kit,
        glyphs: .lucide,
        surface: .clearGlass,
        scheme: .dark,
        drawing: SilkDrawing.self
    )
}

enum SilkDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { SilkStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { Rectangle().fill(.ground) }
    static func aura(_ flight: Flight, around stage: CGRect) -> some View { SilkCloth(flight: flight, stage: stage) }
    static var calm: Double { 0.94 }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: false) }
}
