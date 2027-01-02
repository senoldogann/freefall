import SwiftUI

public extension Look {
    static let eclipse = Look(
        id: "eclipse",
        name: "Güneş Tutulması",
        motto: "Tam tutulma, platin bir taç halkası.",
        palette: KitPalette.night(ground: 0x050506, page: 0x0A0A0C, card: 0x141416, signal: 0xF5E6C8, signalText: 0xF8EFD9, alert: .red, deep: 0xC4B08A, onDeep: 0x050506, onSignal: 0x050506),
        type: .usual(reading: .sanFrancisco, display: .wide),
        corners: Corners(style: .round, chip: 16, button: 22, control: 24, card: 26, island: 16),
        motion: .kit,
        glyphs: .lucide,
        surface: .solid,
        scheme: .dark,
        drawing: EclipseDrawing.self
    )
}

enum EclipseDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { EclipseStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { EclipseBackdrop() }
    static var calm: Double { 0.5 }
    static func badge(_ flight: Flight) -> some View { KitBadge(flight: flight, isRound: true) }
}
