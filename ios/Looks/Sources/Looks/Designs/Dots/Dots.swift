import SwiftUI

public extension Look {
    /// A small instrument: a housing with flat keys and a display made of dots. One of them is red, and where it is, there is
    /// the flight.
    static let dots = Look(
        id: "dots",
        name: "Nokta",
        motto: "Noktalardan bir ekran, tek bir kırmızı nokta.",
        palette: Palette(
            ground: Swatch(light: 0xFFFFFF, dark: 0x000000),
            page: Swatch(light: 0xFFFFFF, dark: 0x000000),
            card: Swatch(light: 0xECEDF0, dark: 0x18191B, lightContrast: 0xF4F5F7, darkContrast: 0x18191B),
            lock: Swatch(light: 0xFFFFFF, dark: 0x0B0C0D),
            quiet: Swatch(light: Shade(0x101214, opacity: 0.1), dark: Shade(0xFFFFFF, opacity: 0.16)),
            line: Swatch(
                light: Shade(0x101214, opacity: 0.07), dark: Shade(0xFFFFFF, opacity: 0.14),
                lightContrast: Shade(0x101214, opacity: 0.6), darkContrast: Shade(0xFFFFFF, opacity: 0.6)
            ),
            ink: Swatch(light: 0x101214, dark: 0xFFFFFF, lightContrast: 0x000000, darkContrast: 0xFFFFFF),
            soft: Swatch(light: 0x54585E, dark: 0xA3A7AD, lightContrast: 0x33363A, darkContrast: 0xD2D5D9),
            signal: Swatch(light: 0xFF2D20, dark: 0xFF2D20, lightContrast: 0xC41507, darkContrast: 0xFF5145),
            onSignal: Swatch(light: 0x000000, dark: 0x000000, lightContrast: 0xFFFFFF, darkContrast: 0x000000),
            signalText: Swatch(light: 0xCC1C0E, dark: 0xFF4538, lightContrast: 0x920D02, darkContrast: 0xFF8A81),
            alert: Swatch(light: 0xCC1C0E, dark: 0xFF4538, lightContrast: 0x920D02, darkContrast: 0xFF8A81),
            deep: Swatch(light: 0xFF2D20, dark: 0xFF2D20, lightContrast: 0xC41507, darkContrast: 0xFF5145),
            onDeep: Swatch(light: 0x000000, dark: 0x000000, lightContrast: 0xFFFFFF, darkContrast: 0x000000),
            alerts: .usual
        ),
        type: TypeStyle(
            wordmark: Cut(.dots, .title, .heavy),
            state: Cut(.dots, .largeTitle, .bold),
            sentence: Cut(.sanFrancisco, .title, .medium),
            question: Cut(.sanFrancisco, .title, .medium),
            place: Cut(.sanFrancisco, .title3, .regular),
            heading: Cut(.sanFrancisco, .headline, .semibold),
            body: Cut(.sanFrancisco, .body, .regular),
            detail: Cut(.sanFrancisco, .subheadline, .regular),
            label: Cut(.sanFrancisco, .subheadline, .semibold),
            number: Cut(.dots, .largeTitle, .bold)
        ),
        corners: Corners(style: .round, chip: 6, button: 6, control: 6, card: 6, island: 10),
        motion: Motion(
            settle: Animation(DotsRipple()),
            flow: .smooth(duration: 0.3),
            quick: .smooth(duration: 0.2),
            drift: .linear(duration: 0.4),
            entrance: .grow(0.94),
            wording: .fade,
            stageRate: StageRate(listening: DotsRipple.steps, working: DotsRipple.steps, asking: DotsRipple.steps)
        ),
        glyphs: .phosphor,
        surface: .solid,
        titleBar: .own,
        scheme: nil,
        drawing: DotsDrawing.self
    )
}

enum DotsDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { DotsStage(flight: flight) }
    /// The housing, which shows between the tiles.
    static func backdrop(_ flight: Flight) -> some View { Rectangle().fill(.ground) }
    static func badge(_ flight: Flight) -> some View { DotsBadge(flight: flight) }
    static func mark(_ flight: Flight) -> some View { DotsMark(flight: flight) }
    static func home(_ parts: HomeParts) -> some View { DotsHome(parts: parts) }
}
