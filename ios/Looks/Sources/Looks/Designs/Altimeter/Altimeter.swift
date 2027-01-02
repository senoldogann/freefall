import SwiftUI

public extension Look {
    /// A glass instrument in front of the sky, whose horizon comes closer on the way down.
    static let altimeter = Look(
        id: "altimeter",
        name: "Altimetre",
        motto: "Gökyüzünün önünde camdan bir gösterge.",
        palette: Palette(
            ground: Swatch(light: 0xE8ECEF, dark: 0x0C0E10, lightContrast: 0xFFFFFF, darkContrast: 0x000000),
            page: Swatch(light: 0xF2F2F7, dark: 0x1C1C1E),
            card: Swatch(light: 0xFFFFFF, dark: 0x2C2C2E),
            lock: Swatch(light: 0xFFFFFF, dark: 0x16191D),
            quiet: Swatch(light: Shade(0x787880, opacity: 0.16), dark: Shade(0x787880, opacity: 0.32)),
            line: Swatch(light: Shade(0x3C3C43, opacity: 0.29), dark: Shade(0x545458, opacity: 0.6)),
            ink: Swatch(light: 0x000000, dark: 0xFFFFFF),
            soft: Swatch(
                light: Shade(0x000000, opacity: 0.68), dark: Shade(0xFFFFFF, opacity: 0.68),
                lightContrast: Shade(0x000000, opacity: 0.85), darkContrast: Shade(0xFFFFFF, opacity: 0.85)
            ),
            // the same orange, a touch darker in light: signs need 3 to 1
            signal: Swatch(light: 0xF24E07, dark: 0xFF5A1F, lightContrast: 0xC93A05, darkContrast: 0xFF8A5C),
            onSignal: Swatch(light: 0x000000, dark: 0x000000, lightContrast: 0xFFFFFF, darkContrast: 0x000000),
            signalText: Swatch(light: 0xB23303, dark: 0xFF9970, lightContrast: 0x8A2600, darkContrast: 0xFFB08F),
            alert: Swatch(light: 0xB23303, dark: 0xFF9970, lightContrast: 0x8A2600, darkContrast: 0xFFB08F),
            deep: Swatch(light: 0xC93A05, dark: 0xC93A05, lightContrast: 0xA52E02, darkContrast: 0xA52E02),
            onDeep: Swatch(light: 0xFFFFFF, dark: 0xFFFFFF),
            // cold crimson so a question card does not clash with the orange look
            alerts: Alerts(
                warning: Swatch(light: 0x9C003D, dark: 0xFFA2BC, lightContrast: 0x7A0038, darkContrast: 0xFFB8CC),
                badge: 0xD93A2E,
                onBadge: 0xFFFFFF,
                danger: Alerts.usual.danger
            )
        ),
        type: TypeStyle(
            wordmark: Cut(.sanFrancisco, .headline, .semibold).width(.expanded),
            state: Cut(.sanFrancisco, .headline, .semibold),
            sentence: Cut(.sanFrancisco, .title2, .semibold),
            question: Cut(.sanFrancisco, .title, .semibold),
            place: Cut(.sanFrancisco, .title3, .regular),
            heading: Cut(.sanFrancisco, .headline, .semibold),
            body: Cut(.sanFrancisco, .body, .regular),
            detail: Cut(.sanFrancisco, .subheadline, .regular),
            label: Cut(.sanFrancisco, .subheadline, .semibold),
            number: Cut(.rounded, .largeTitle, .semibold)
        ),
        corners: Corners(style: .smooth, chip: 14, button: 16, control: 20, card: 24, island: 15),
        motion: Motion(
            settle: .spring(duration: 0.7, bounce: 0.25),
            flow: .smooth,
            quick: .smooth(duration: 0.35),
            drift: .smooth(duration: 0.9),
            entrance: .rise(24),
            wording: .fade,
            stageRate: StageRate(listening: 30, working: nil, asking: nil)
        ),
        glyphs: .phosphor,
        surface: .glass,
        scheme: nil,
        drawing: AltimeterDrawing.self
    )
}

enum AltimeterDrawing: Drawing {
    static func stage(_ flight: Flight) -> some View { AltimeterStage(flight: flight) }
    static func backdrop(_ flight: Flight) -> some View { AltimeterBackdrop(flight: flight) }
    static func badge(_ flight: Flight) -> some View { AltimeterBadge(flight: flight) }
}
