import SwiftUI

public extension Look {
    /// A concert poster without a picture: one word as high as the wall, in two colours.
    static let poster = Look(
        id: "poster",
        name: "Afiş",
        motto: "Konuşan bir konser afişi: tek kelime, iki renk.",
        palette: PosterPrint.sheet.palette,
        type: PosterType.usual.style,
        corners: Corners(style: .round, chip: 0, button: 0, control: 0, card: 0, island: 8),
        motion: Motion(
            settle: .spring(duration: 0.2, bounce: 0.28),
            flow: .easeOut(duration: 0.16),
            quick: .easeOut(duration: 0.12),
            // the red sheet falls a little ahead of its word
            drift: .easeOut(duration: 0.13),
            entrance: .slide(32),
            wording: .slide(16),
            // a line falls in a sixth of a second, which 30 pictures a second would show as four jumps
            stageRate: StageRate(listening: 60, working: 60, asking: nil)
        ),
        glyphs: .phosphor,
        surface: .solid,
        titleBar: .own,
        scheme: nil,
        drawing: PosterDrawing.self
    )
}

enum PosterDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { PosterStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { PosterBackdrop(flight: flight) }
    static func badge(_ flight: Flight) -> some View { PosterBadge(flight: flight) }
    static func mark(_ flight: Flight) -> some View { PosterMark(flight: flight) }
    static func home(_ parts: HomeParts) -> some View { PosterHome(parts: parts) }
}
