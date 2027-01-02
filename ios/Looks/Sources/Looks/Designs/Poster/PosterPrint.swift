import SwiftUI

/// The poster is printed in two colours: one for the paper and one for everything on it. Its parts are printed apart, so that
/// a block can have the two the other way round.
struct PosterPrint: Sendable {
    let name: String
    let palette: Palette

    /// Black on yellow, or yellow on black in the dark.
    static let sheet = PosterPrint(name: "sheet", paper: day, ink: night, card: Swatch(light: 0xFFFFFF, dark: 0x222222), line: night)
    /// The sheet while the owner has to decide, and its badge tile.
    static let alarm = PosterPrint(name: "alarm", paper: red, ink: white, card: black, line: black)
    static let alarmTile = PosterPrint(name: "alarmTile", paper: white, ink: red, card: none, line: none)

    static let all = [sheet, alarm, alarmTile]

    // pure black and white text is left to iOS, which mixes it with what is behind it
    private static let day = Swatch(light: 0xFFD500, dark: 0x000000)
    private static let night = Swatch(light: 0x050505, dark: 0xFFD500)
    private static let red = Swatch(light: 0xE5231B, dark: 0xE5231B, lightContrast: 0xC4140D, darkContrast: 0xC4140D)
    /// The red of the alarm sheet, dark enough for yellow paper and light enough for black.
    private static let redText = Swatch(light: 0xB5120B, dark: 0xFF7466, lightContrast: 0x8F0A05, darkContrast: 0xFFA198)
    private static let alerts = Alerts(warning: redText, badge: red, onBadge: white, danger: redText)
    private static let white: Swatch = 0xFEFEFE
    private static let black: Swatch = 0x050505
    private static let none = Swatch(light: Shade(0x000000, opacity: 0), dark: Shade(0x000000, opacity: 0))

    private init(name: String, paper: Swatch, ink: Swatch, card: Swatch, line: Swatch) {
        self.name = name
        palette = Palette(
            ground: paper, page: paper, card: card, lock: paper, quiet: Swatch(light: 0xEBEBE6, dark: 0x333333), line: line,
            ink: ink, soft: ink, signal: ink, onSignal: paper, signalText: ink, alert: ink, deep: ink, onDeep: paper, alerts: Self.alerts
        )
    }
}

extension View {
    /// Prints a part of the poster in other colours.
    func printed(_ print: PosterPrint) -> some View { modifier(Reprinting(name: print.name, palette: print.palette)) }
}

/// Gives a part of the poster a look of its own, which differs from the one around it in its colours.
private struct Reprinting: ViewModifier {
    let name: String
    let palette: Palette
    @Environment(\.look) private var look
    @Environment(\.colorScheme) private var scheme
    @Environment(\.colorSchemeContrast) private var contrast

    func body(content: Content) -> some View {
        let look = changed
        content.foregroundStyle(.ink).tint(look.palette.ink.shade(scheme, contrast).color).environment(\.look, look)
    }

    private var changed: Look {
        Look(
            // SwiftUI takes two looks of one name for the same
            id: Look.ID(rawValue: "\(look.id.rawValue).\(name)"), name: look.called.name, motto: look.called.motto, palette: palette,
            type: look.type, corners: look.corners, motion: look.motion, glyphs: look.glyphs, surface: look.surface,
            scheme: look.scheme, drawing: look.drawing
        )
    }
}
