import SwiftUI

/// Palettes of the 2027 looks. Ink and soft stay the proven reading colours; each look brings its own ground and signal.
enum KitPalette {
    private static func s(_ hex: UInt32) -> Shade { Shade(hex, opacity: 1) }

    static func paper(ground: UInt32, page: UInt32, card: UInt32, signal: UInt32, signalText: UInt32, deep: UInt32, onDeep: UInt32 = 0xFFFFFF, onSignal: UInt32 = 0xFFFFFF) -> Palette {
        Palette(
            ground: Swatch(light: s(ground), dark: 0x0C0E12, lightContrast: 0xFFFFFF, darkContrast: 0x000000),
            page: Swatch(light: s(page), dark: 0x14171C),
            card: Swatch(light: s(card), dark: 0x1C2026),
            lock: Swatch(light: s(card), dark: 0x101318),
            quiet: Swatch(light: Shade(0x12233A, opacity: 0.10), dark: Shade(0xDCE8F5, opacity: 0.17)),
            line: Swatch(light: Shade(0x12233A, opacity: 0.20), dark: Shade(0xDCE8F5, opacity: 0.22)),
            ink: Swatch(light: 0x0C1524, dark: 0xF1F5F9, lightContrast: 0x000000, darkContrast: 0xFFFFFF),
            soft: Swatch(light: 0x3F4C5C, dark: 0xA3AFBE, lightContrast: 0x2C3747, darkContrast: 0xD0D9E3),
            signal: Swatch(light: s(signal), dark: 0xD6E4F0, lightContrast: s(signalText), darkContrast: 0xF1F5F9),
            onSignal: Swatch(light: s(onSignal), dark: 0x0C1524),
            signalText: Swatch(light: s(signalText), dark: 0xE4EEF6, lightContrast: s(signalText), darkContrast: 0xF1F5F9),
            deep: Swatch(light: s(deep), dark: s(deep)),
            onDeep: Swatch(light: s(onDeep), dark: s(onDeep))
        )
    }

    static func night(ground: UInt32, page: UInt32, card: UInt32, signal: UInt32, signalText: UInt32, deep: UInt32, onDeep: UInt32 = 0xFFFFFF, onSignal: UInt32 = 0x0C1524) -> Palette {
        Palette(
            ground: Swatch(light: 0xF4F1EA, dark: s(ground), lightContrast: 0xFFFFFF, darkContrast: 0x000000),
            page: Swatch(light: 0xEFEBE3, dark: s(page)),
            card: Swatch(light: 0xFFFFFF, dark: s(card)),
            lock: Swatch(light: 0xFFFFFF, dark: s(page)),
            quiet: Swatch(light: Shade(0x12233A, opacity: 0.10), dark: Shade(0xDCE8F5, opacity: 0.17)),
            line: Swatch(light: Shade(0x12233A, opacity: 0.20), dark: Shade(0xDCE8F5, opacity: 0.22)),
            ink: Swatch(light: 0x0C1524, dark: 0xF1F5F9, lightContrast: 0x000000, darkContrast: 0xFFFFFF),
            soft: Swatch(light: 0x3F4C5C, dark: 0xB7C0CC, lightContrast: 0x2C3747, darkContrast: 0xD0D9E3),
            signal: Swatch(light: s(signalText), dark: s(signal), lightContrast: s(signalText), darkContrast: s(signal)),
            onSignal: Swatch(light: 0xFFFFFF, dark: s(onSignal)),
            signalText: Swatch(light: s(signalText), dark: s(signalText), lightContrast: s(signalText), darkContrast: 0xF1F5F9),
            deep: Swatch(light: s(deep), dark: s(deep)),
            onDeep: Swatch(light: s(onDeep), dark: s(onDeep))
        )
    }
}

extension TypeStyle {
    static func kit(display: Family, reading: Family = .sanFrancisco) -> TypeStyle {
        TypeStyle(
            wordmark: Cut(display, .headline, .semibold),
            state: Cut(reading, .headline, .semibold),
            sentence: Cut(display, .title2, .semibold),
            question: Cut(display, .title, .semibold),
            place: Cut(reading, .title3, .regular),
            heading: Cut(reading, .headline, .semibold),
            body: Cut(reading, .body, .regular),
            detail: Cut(reading, .subheadline, .regular),
            label: Cut(reading, .subheadline, .semibold),
            number: Cut(display, .largeTitle, .semibold)
        )
    }
}

extension Motion {
    static func kit(settle: Animation = .spring(duration: 0.7, bounce: 0.22), entrance: Entrance = .rise(18), listening: Double? = 30, working: Double? = 24) -> Motion {
        Motion(
            settle: settle,
            flow: .smooth(duration: 0.45),
            quick: .smooth(duration: 0.28),
            drift: .smooth(duration: 1.1),
            entrance: entrance,
            wording: .fade,
            stageRate: StageRate(listening: listening, working: working, asking: 12)
        )
    }
}
