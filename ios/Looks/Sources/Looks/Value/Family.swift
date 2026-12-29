import SwiftUI

/// A family of letters: four that come with iOS, and seven open ones that tools/looks/fonts.py cuts for the app.
public enum Family: String, Codable, Hashable, Sendable, CaseIterable, Identifiable {
    case sanFrancisco, rounded, newYork, mono
    case soft, wide, poster, cockpit, paper, dots, grotesk

    public var id: Self { self }

    public var name: String {
        switch self {
        case .sanFrancisco: "San Francisco"
        case .rounded: "SF Rounded"
        case .newYork: "New York"
        case .mono: "SF Mono"
        case .soft: localized("Yumuşak")
        case .wide: localized("Geniş")
        case .poster: localized("Afiş")
        case .cockpit: localized("Kokpit")
        case .paper: localized("Kitap")
        case .dots: localized("Nokta")
        case .grotesk: localized("Grotesk")
        }
    }

    enum Source {
        case system(Font.Design)
        /// What the names of its files begin with.
        case bundled(String)
    }

    var source: Source {
        switch self {
        case .sanFrancisco: .system(.default)
        case .rounded: .system(.rounded)
        case .newYork: .system(.serif)
        case .mono: .system(.monospaced)
        case .soft: .bundled("FreefallSoft")
        case .wide: .bundled("FreefallWide")
        case .poster: .bundled("FreefallPoster")
        case .cockpit: .bundled("FreefallCockpit")
        case .paper: .bundled("FreefallPaper")
        case .dots: .bundled("FreefallDots")
        case .grotesk: .bundled("FreefallGrotesk")
        }
    }

    /// The names of its font files, from light to heavy. None for a family of iOS.
    public var files: [String] {
        guard case let .bundled(name) = source else { return [] }
        return ["Regular", "SemiBold", "Bold", "Heavy"].map { "\(name)-\($0)" }
    }

    /// The file for a weight, one step heavier with Bold Text.
    static func file(in files: [String], for weight: Font.Weight, isBold: Bool) -> String {
        let step = switch weight {
        case .medium, .semibold: 1
        case .bold: 2
        case .heavy, .black: 3
        default: 0
        }
        return files[min(step + (isBold ? 1 : 0), files.count - 1)]
    }
}
