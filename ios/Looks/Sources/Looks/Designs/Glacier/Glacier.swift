import SwiftUI

public extension Look {
    static let glacier = Look(
        id: "glacier",
        name: "Buzul",
        motto: "Oyulmuş buz levha, donmuş ses halkaları.",
        palette: KitPalette.paper(ground: 0xE4EEF4, page: 0xF2F7FA, card: 0xFFFFFF, signal: 0x3A6F8C, signalText: 0x24556E, glow: 0x9AD8F2, alert: .red, deep: 0x24556E),
        type: .usual(reading: .sanFrancisco, display: .soft),
        corners: Corners(style: .smooth, chip: 16, button: 20, control: 22, card: 24, island: 14),
        motion: .kit,
        glyphs: .lucide,
        surface: .clearGlass,
        scheme: .light,
        drawing: GlacierDrawing.self
    )
}

enum GlacierDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { GlacierStage(flight: flight) }
    /// Under the ice that `GlacierSlab` draws.
    static func backdrop(_ flight: Flight) -> some View { Rectangle().fill(.ground) }
    static func aura(_ flight: Flight, around stage: CGRect) -> some View { GlacierSlab(flight: flight, stage: stage) }
    static var calm: Double { 0.62 }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: true) }
}
