import SwiftUI

/// One look of Freefall: values for all that can be said in numbers, and a `Drawing` for what has to be drawn.
///
/// To add a look, here "Poster":
/// 1. `Designs/Poster/Poster.swift` with `extension Look { static let poster = Look(id: "poster", …) }`. Altimeter.swift is
///    the example; the comments of `Palette`, `TypeStyle`, `Corners` and `Motion` say what each value is for.
/// 2. Next to it `enum PosterDrawing: Drawing` with a stage, a backdrop, a badge and a home, each a view in a file of its
///    own. They get a `Flight` or `HomeParts` and nothing else: no timers, no `TimelineView`, no state of the app. What
///    goes round is drawn from `flight.time`. `Fitted` gives a drawing its size, `Scrolling` holds what may get long.
/// 3. The line `.poster,` in `Look.all`. No other shared file changes.
/// 4. `ios/Looks/Icons/poster/` with `icon.json` and an SVG for each layer, then `uv run tools/looks/icons.py poster`.
/// 5. In `ios/Looks`: `swift test`, then `swift run LooksShots poster`, and look at every picture it makes.
///
/// Colours are `.foregroundStyle(.signal)` or `colors.signal`, text is `.typeset(\.sentence)`, letters in a drawing are
/// `lettering.font(cut, points:)`, signs are `Sign(.microphone)`, cards and buttons stand on `.surface(.card, in:
/// look.corners[\.card])`, springs come from `look.motion`. Do not use `Color.black`, `.font(.body)` or
/// `Image(systemName:)`: they follow neither the look nor what the owner chose.
public struct Look: Identifiable, Sendable {
    /// A name that never changes, because it is stored and travels to the lock screen.
    public struct ID: RawRepresentable, Codable, Hashable, Sendable, ExpressibleByStringLiteral {
        public let rawValue: String
        public init(rawValue: String) { self.rawValue = rawValue }
        public init(stringLiteral name: String) { rawValue = name }
    }

    public let id: ID
    /// In Turkish, as the owner reads it, with one sentence that says what it is like.
    public let name: String
    public let motto: String
    public let palette: Palette
    public internal(set) var type: TypeStyle
    public let corners: Corners
    public internal(set) var motion: Motion
    public let glyphs: GlyphSet
    public let surface: Surface
    public let titleBar: TitleBar
    /// Nil follows the phone. Otherwise the look exists only in light or only in dark.
    public let scheme: ColorScheme?
    let drawing: any Drawing.Type
}

public extension Look {
    /// Every look there is, in the order of the settings.
    static let all: [Look] = [
        .altimeter,
    ]

    /// One that is gone, such as in an activity that an older version started, becomes the first.
    static func named(_ id: ID) -> Look { all.first { $0.id == id } ?? .altimeter }
}

extension Look: Equatable {
    /// Two looks of one name differ only in what the owner's settings made of them.
    public static func == (one: Look, other: Look) -> Bool { one.id == other.id && one.type == other.type && one.motion == other.motion }
}

/// Who draws "Freefall" and the button of the settings at the top of the screen.
public enum TitleBar: Hashable, Sendable {
    /// iOS, in its own bar.
    case system
    /// The look, which has to place `HomeParts.wordmark` and `HomeParts.settings` itself.
    case own
}

public extension EnvironmentValues {
    @Entry internal(set) var look = Look.altimeter
    /// The family the owner chose over the one of the look.
    @Entry internal(set) var family: Family?
    /// Shown but not used, as in the settings: nothing scrolls, nothing can be typed, and glass is only hinted at.
    @Entry internal(set) var isPicture = false
}
