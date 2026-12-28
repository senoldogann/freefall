import SwiftUI

public extension Look {
    /// Oyulmuş buz levha, donmuş ses halkaları.
    static let glacier = Look(
        id: "glacier",
        name: "Buzul",
        motto: "Oyulmuş buz levha, donmuş ses halkaları.",
        palette: KitPalette.paper(ground: 0xE4EEF4, page: 0xF2F7FA, card: 0xFFFFFF, signal: 0x3A6F8C, signalText: 0x24556E, glow: 0x9AD8F2, alert: .red, deep: 0x24556E),
        type: .kit(display: .soft),
        corners: Corners(style: .smooth, chip: 16, button: 20, control: 22, card: 24, island: 14),
        motion: .kit(),
        glyphs: .lucide,
        surface: .clearGlass,
        titleBar: .own,
        scheme: .light,
        drawing: GlacierDrawing.self
    )
}

enum GlacierDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { GlacierStage(flight: flight) }
    /// Under the ice that `GlacierSlab` draws.
    static func backdrop(_ flight: Flight) -> some View { Rectangle().fill(.ground) }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: true) }
    static func home(_ parts: HomeParts) -> some View { KitHome(parts: parts, plan: KitPlan(order: [.stage, .words], alignment: .center, share: 0.42, keys: .rail, ideas: nil, margin: 14, calm: 0.62)) { GlacierSlab(flight: $0, stage: $1) } }
}
