import SwiftUI

/// A colour in sRGB. A plain number, such as `0xFF5A1F`, is an opaque one.
public struct Shade: Hashable, Sendable, ExpressibleByIntegerLiteral {
    public let hex: UInt32
    public let opacity: Double

    public init(_ hex: UInt32, opacity: Double) {
        self.hex = hex
        self.opacity = opacity
    }

    public init(integerLiteral hex: UInt32) { self.init(hex, opacity: 1) }

    /// Red, green and blue, each 0...1.
    public var parts: [Double] { [16, 8, 0].map { Double(hex >> $0 & 0xFF) / 255 } }

    public var color: Color { Color(.sRGB, red: parts[0], green: parts[1], blue: parts[2], opacity: opacity) }

    /// How light red, green and blue are together, 0...1, as WCAG counts it.
    public static func luminance(of parts: [Double]) -> Double {
        let light = parts.map { $0 <= 0.04045 ? $0 / 12.92 : pow(($0 + 0.055) / 1.055, 2.4) }
        return 0.2126 * light[0] + 0.7152 * light[1] + 0.0722 * light[2]
    }
}

/// One colour in the four variants that iOS asks for. A plain number is the same in all of them, for a look that exists only
/// in light or only in dark.
public struct Swatch: Hashable, Sendable, ExpressibleByIntegerLiteral {
    public let light: Shade
    public let dark: Shade
    /// With Increase Contrast switched on.
    public let lightContrast: Shade
    public let darkContrast: Shade

    public init(light: Shade, dark: Shade, lightContrast: Shade, darkContrast: Shade) {
        self.light = light
        self.dark = dark
        self.lightContrast = lightContrast
        self.darkContrast = darkContrast
    }

    /// For a colour that has contrast enough as it is.
    public init(light: Shade, dark: Shade) {
        self.init(light: light, dark: dark, lightContrast: light, darkContrast: dark)
    }

    public init(integerLiteral hex: UInt32) { self.init(light: Shade(hex, opacity: 1), dark: Shade(hex, opacity: 1)) }

    public func shade(_ scheme: ColorScheme, _ contrast: ColorSchemeContrast) -> Shade {
        switch (scheme, contrast) {
        case (.dark, .increased): darkContrast
        case (.dark, _): dark
        case (_, .increased): lightContrast
        default: light
        }
    }
}

/// The colours of a look by what they are for. A test checks every pair that is used for enough contrast.
public struct Palette: Hashable, Sendable {
    /// Behind the whole screen, and what text on the backdrop is checked against.
    public let ground: Swatch
    /// Behind the settings.
    public let page: Swatch
    /// Cards, rows and controls wherever there is no glass.
    public let card: Swatch
    /// The card on the lock screen.
    public let lock: Swatch
    /// Buttons that matter less, on a card or in the Dynamic Island.
    public let quiet: Swatch
    /// Hairlines.
    public let line: Swatch
    /// What is read.
    public let ink: Swatch
    /// What matters less but still has to be read.
    public let soft: Swatch
    /// The one strong colour, for signs and drawings.
    public let signal: Swatch
    /// Text and signs on a surface in the strong colour.
    public let onSignal: Swatch
    /// The strong colour as text.
    public let signalText: Swatch
    /// What went wrong and what the owner has to see to, as a text on the main screen. There a look may keep to its one strong colour;
    /// the pages of the settings take `alerts`.
    public let alert: Swatch
    /// The button that does the thing.
    public let deep: Swatch
    public let onDeep: Swatch
    public let alerts: Alerts
}

/// What is wrong, and what takes something away. Never in the colour of what is fine or of what can be tapped: a glance has to be
/// enough to tell them apart.
public struct Alerts: Hashable, Sendable {
    /// Words and signs that say so.
    public let warning: Swatch
    /// Behind a large warning sign, and the sign on it.
    public let badge: Swatch
    public let onBadge: Swatch
    /// What deletes, always a red.
    public let danger: Swatch

    /// Amber and red, for a look whose own strong colour is another one.
    static let usual = Alerts(
        warning: Swatch(light: 0x705300, dark: 0xFFC53D, lightContrast: 0x544200, darkContrast: 0xFFE66B),
        badge: 0xFFB800,
        onBadge: 0x1A1200,
        danger: Swatch(light: 0xC2102E, dark: 0xFF7A80, lightContrast: 0x960019, darkContrast: 0xFFA6AA)
    )
}
