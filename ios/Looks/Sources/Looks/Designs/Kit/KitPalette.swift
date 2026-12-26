import SwiftUI

/// Palettes of the 2027 looks. Ink and soft stay the proven reading colours; each look brings its own ground and signal.
enum KitPalette {
    /// What went wrong stands in a colour that the look uses for nothing else: amber, or a red where the look itself is amber or paper.
    enum Alert {
        case amber, red

        fileprivate var alerts: Alerts { self == .amber ? Self.ambers : Self.reds }

        /// The usual ones, but by day a little more yellow, because two of the looks on paper are red themselves.
        private static let ambers = Alerts(
            warning: Swatch(light: 0x706000, dark: usual.warning.dark, lightContrast: usual.warning.lightContrast, darkContrast: usual.warning.darkContrast),
            badge: usual.badge,
            onBadge: usual.onBadge,
            danger: usual.danger
        )

        /// By day a cold red, which nobody takes for the burnt orange of ceramic and capsule.
        private static let reds = Alerts(
            warning: Swatch(light: 0xB3003C, dark: 0xFF9485, lightContrast: 0x8F0034, darkContrast: 0xFFB9AE),
            badge: 0xD93A2E,
            onBadge: 0xFFFFFF,
            danger: usual.danger
        )

        private static let usual = Alerts.usual
    }

    private static func s(_ hex: UInt32) -> Shade { Shade(hex, opacity: 1) }

    /// `glow` is the signal where it is dark: in the Dynamic Island, and wherever the app is.
    static func paper(ground: UInt32, page: UInt32, card: UInt32, signal: UInt32, signalText: UInt32, glow: UInt32, alert: Alert, deep: UInt32, onDeep: UInt32 = 0xFFFFFF, onSignal: UInt32 = 0xFFFFFF) -> Palette {
        Palette(
            ground: Swatch(light: s(ground), dark: 0x0C0E12, lightContrast: 0xFFFFFF, darkContrast: 0x000000),
            page: Swatch(light: s(page), dark: 0x14171C),
            card: Swatch(light: s(card), dark: 0x1C2026),
            lock: Swatch(light: s(card), dark: 0x101318),
            quiet: Swatch(light: Shade(0x12233A, opacity: 0.10), dark: Shade(0xDCE8F5, opacity: 0.17)),
            line: Swatch(light: Shade(0x12233A, opacity: 0.20), dark: Shade(0xDCE8F5, opacity: 0.22)),
            ink: Swatch(light: 0x0C1524, dark: 0xF1F5F9, lightContrast: 0x000000, darkContrast: 0xFFFFFF),
            soft: Swatch(light: 0x3F4C5C, dark: 0xA3AFBE, lightContrast: 0x2C3747, darkContrast: 0xD0D9E3),
            signal: Swatch(light: s(signal), dark: s(glow), lightContrast: s(signalText), darkContrast: s(glow)),
            onSignal: Swatch(light: s(onSignal), dark: 0x0C1524),
            signalText: Swatch(light: s(signalText), dark: s(glow), lightContrast: s(signalText), darkContrast: 0xF1F5F9),
            alert: alert.alerts.warning,
            deep: Swatch(light: s(deep), dark: s(deep)),
            onDeep: Swatch(light: s(onDeep), dark: s(onDeep)),
            alerts: alert.alerts
        )
    }

    /// For a look that exists only at night. The lock screen follows iOS and not the look, so by day it is as dark there as well.
    static func night(ground: UInt32, page: UInt32, card: UInt32, signal: UInt32, signalText: UInt32, alert: Alert, deep: UInt32, onDeep: UInt32 = 0xFFFFFF, onSignal: UInt32 = 0x0C1524) -> Palette {
        Palette(
            ground: Swatch(night: s(ground), contrast: 0x000000),
            page: Swatch(night: s(page), contrast: s(page)),
            card: Swatch(night: s(card), contrast: s(card)),
            lock: Swatch(night: s(page), contrast: s(page)),
            quiet: Swatch(night: Shade(0xDCE8F5, opacity: 0.17), contrast: Shade(0xDCE8F5, opacity: 0.17)),
            line: Swatch(night: Shade(0xDCE8F5, opacity: 0.22), contrast: Shade(0xDCE8F5, opacity: 0.22)),
            ink: Swatch(night: 0xF1F5F9, contrast: 0xFFFFFF),
            soft: Swatch(night: 0xB7C0CC, contrast: 0xD0D9E3),
            signal: Swatch(night: s(signal), contrast: s(signal)),
            onSignal: Swatch(night: s(onSignal), contrast: s(onSignal)),
            signalText: Swatch(night: s(signalText), contrast: 0xF1F5F9),
            alert: alert.alerts.warning.atNight,
            deep: Swatch(night: s(deep), contrast: s(deep)),
            onDeep: Swatch(night: s(onDeep), contrast: s(onDeep)),
            alerts: alert.alerts
        )
    }
}

extension Swatch {
    fileprivate init(night: Shade, contrast: Shade) { self.init(light: night, dark: night, lightContrast: contrast, darkContrast: contrast) }

    /// The dark one, also by day.
    fileprivate var atNight: Swatch { Swatch(night: dark, contrast: darkContrast) }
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
