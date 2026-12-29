import Foundation

/// The language of the app, as iOS chooses it: Turkish for whoever prefers that, else English.
public enum Language: String, Sendable {
    case turkish = "tr"
    case english = "en"

    /// In pictures and tests, where there is no app that iOS could choose one for.
    @TaskLocal public static var rehearsed: Language?

    /// What has no languages of its own, such as a test, speaks as the texts are written.
    private static let ofTheApp: Language = Bundle.main.localizations.contains(turkish.rawValue) ? Language(rawValue: Bundle.main.preferredLocalizations.first ?? "") ?? .english : .turkish

    public static var now: Language { rehearsed ?? ofTheApp }

    /// For dates, times and money. English is written as the phone writes it where he lives.
    public var locale: Locale {
        switch self {
        case .turkish: Locale(identifier: "tr_TR")
        case .english: Self.rehearsed == nil ? .autoupdatingCurrent : Locale(identifier: "en_US")
        }
    }

    /// The texts of this language in a bundle that has a catalog. Asked itself, a bundle would go by the settings of iOS and not by `now`.
    public func bundle(in bundle: Bundle) -> Bundle { bundle.path(forResource: rawValue, ofType: "lproj").flatMap(Bundle.init(path:)) ?? bundle }

    private static let bundles: [Language: Bundle] = [.turkish: Language.turkish.bundle(in: .module), .english: Language.english.bundle(in: .module)]
    fileprivate var texts: Bundle { Self.bundles[self] ?? .module }
}

/// A text of this package in the language of now. It is written in Turkish here, and in English in `Localizable.xcstrings`.
func localized(_ text: String.LocalizationValue) -> String {
    String(localized: text, bundle: Language.now.texts)
}
