import SwiftUI

/// What the owner chose on the page "Görünüm".
public struct Taste: Hashable, Sendable {
    public var look: Look.ID
    /// Nil leaves the letters to the look.
    public var family: Family?
    public var size: TextSize

    public init(look: Look.ID, family: Family?, size: TextSize) {
        self.look = look
        self.family = family
        self.size = size
    }

    /// Where each choice is stored.
    public static let lookKey = "look"
    public static let familyKey = "family"
    public static let sizeKey = "textSize"

    public static func stored(in defaults: UserDefaults) -> Taste {
        Taste(
            look: defaults.string(forKey: lookKey).map(Look.ID.init(rawValue:)) ?? Look.altimeter.id,
            family: defaults.string(forKey: familyKey).flatMap(Family.init(rawValue:)),
            size: defaults.string(forKey: sizeKey).flatMap(TextSize.init(rawValue:)) ?? .system
        )
    }
}

/// How large text is: as in iOS, or one of four steps of its scale.
public enum TextSize: String, Hashable, Sendable, CaseIterable, Identifiable {
    case system, small, medium, large, huge

    public var id: Self { self }

    public var name: String {
        switch self {
        case .system: localized("iOS'teki gibi")
        case .small: localized("Küçük")
        case .medium: localized("Orta")
        case .large: localized("Büyük")
        case .huge: localized("Çok büyük")
        }
    }

    public var step: DynamicTypeSize? {
        switch self {
        case .system: nil
        case .small: .small
        case .medium: .large
        case .large: .xxLarge
        case .huge: .accessibility1
        }
    }
}

/// The look as it travels to the Dynamic Island, to the lock screen and along with an alarm.
///
/// The lock screen gets colours that are fixed when the message is sent: on iOS 27 an idle phone draws text that follows the
/// system in white on a card that is still light (github.com/intent-hq/ios/pull/1139).
public struct Outfit: Codable, Hashable, Sendable {
    public let look: Look.ID
    public let family: Family?
    /// Whether the app is dark.
    public let isDark: Bool

    public init(look: Look.ID, family: Family?, isDark: Bool) {
        self.look = look
        self.family = family
        self.isDark = isDark
    }

    /// For messages from before there were looks.
    public static let first = Outfit(look: Look.altimeter.id, family: nil, isDark: true)

    public init(from decoder: any Decoder) throws {
        let fields = try decoder.container(keyedBy: CodingKeys.self)
        // a family that is gone leaves the letters to the look
        let family = try fields.decodeIfPresent(String.self, forKey: .family).flatMap(Family.init(rawValue:))
        self.init(look: try fields.decode(Look.ID.self, forKey: .look), family: family, isDark: try fields.decode(Bool.self, forKey: .isDark))
    }

    public var scheme: ColorScheme { isDark ? .dark : .light }

    /// A colour that stays the same whatever the phone does.
    public func color(_ role: KeyPath<Palette, Swatch>, _ contrast: ColorSchemeContrast) -> Color {
        Look.named(look).palette[keyPath: role].shade(scheme, contrast).color
    }

    /// The thin line around the Dynamic Island, and the button that stops a ringing alarm. Both are on black.
    public var keyline: Color { Look.named(look).palette.signal.dark.color }

    /// Text on that button.
    public var onKeyline: Color { Look.named(look).palette.onSignal.dark.color }
}
