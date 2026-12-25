import SwiftUI

public extension Look {
    /// Fildişi dalgalar, başparmak yayında işaretler.
    static let thumb = Look(
        id: "thumb",
        name: "Başparmak Yayı",
        motto: "Fildişi dalgalar, başparmak yayında işaretler.",
        palette: KitPalette.paper(ground: 0xFBF6EE, page: 0xFFF9F2, card: 0xFFFFFF, signal: 0xC2412D, signalText: 0x9A2A1C, deep: 0x9A2A1C, onDeep: 0xFFFFFF, onSignal: 0xFFFFFF),
        type: .kit(display: .soft),
        corners: Corners(style: .round, chip: 20, button: 26, control: 28, card: 30, island: 16),
        motion: .kit(),
        glyphs: .phosphor,
        surface: .solid,
        titleBar: .own,
        scheme: .light,
        drawing: ThumbDrawing.self
    )
}

enum ThumbDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { ThumbStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { ThumbBackdrop() }
    static func badge(_ flight: Flight) -> some View { ThumbBadge(flight: flight) }
    static func home(_ parts: HomeParts) -> some View { KitHome(parts: parts, layout: .thumb, past: .history) }
}
