import SwiftUI

/// One look of Freefall: values for all that can be said in numbers, and a `Drawing` for what has to be drawn.
///
/// To add a look, here "Poster":
/// 1. `Designs/Poster/Poster.swift` with `extension Look { static let poster = Look(id: "poster", …) }`. Altimeter.swift is
///    the example; the comments of `Palette`, `TypeStyle`, `Corners` and `Motion` say what each value is for.
/// 2. Next to it `enum PosterDrawing: Drawing` with a stage, a backdrop, a badge and a home, each a view in a file of its
///    own if it draws anything of its own. They get a `Flight` or `HomeParts` and nothing else: no timers, no `TimelineView`, no state of the app. What
///    goes round on the stage is drawn from `flight.time`, as often as the `StageRate` of the look says. `Fitted` gives a
///    drawing its size, `Scrolling` holds what may get long.
/// 3. The line `.poster,` in Designs/All.swift. No other shared file changes.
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

    /// Every text and every sign holds the look it is drawn in, and SwiftUI copies them on the stack. As values, one row of the settings took nearly
    /// all of the 1 MB that iOS gives the main thread, and the app ended there. So there is one of each look, and it is only pointed at.
    private let values: Values

    init(
        id: ID, name: String.LocalizationValue, motto: String.LocalizationValue, palette: Palette, type: TypeStyle, corners: Corners, motion: Motion, glyphs: GlyphSet, surface: Surface,
        titleBar: TitleBar, scheme: ColorScheme?, drawing: any Drawing.Type
    ) {
        values = Values(
            id: id, name: name, motto: motto, palette: palette, type: type, corners: corners, motion: motion, glyphs: glyphs, surface: surface,
            titleBar: titleBar, scheme: scheme, drawing: drawing
        )
    }

    public var id: ID { values.id }
    /// As the owner reads it, with one sentence that says what it is like.
    public var name: String { localized(values.name) }
    public var motto: String { localized(values.motto) }
    /// For another look that is still this one.
    var called: (name: String.LocalizationValue, motto: String.LocalizationValue) { (values.name, values.motto) }
    public var palette: Palette { values.palette }
    public var type: TypeStyle { values.type }
    public var corners: Corners { values.corners }
    public var motion: Motion { values.motion }
    public var glyphs: GlyphSet { values.glyphs }
    public var surface: Surface { values.surface }
    public var titleBar: TitleBar { values.titleBar }
    /// Nil follows the phone. Otherwise the look exists only in light or only in dark.
    public var scheme: ColorScheme? { values.scheme }
    var drawing: any Drawing.Type { values.drawing }

    /// The same look, moving in another way.
    func moving(_ motion: Motion) -> Look {
        Look(
            id: id, name: called.name, motto: called.motto, palette: palette, type: type, corners: corners, motion: motion, glyphs: glyphs, surface: surface,
            titleBar: titleBar, scheme: scheme, drawing: drawing
        )
    }

    private final class Values: Sendable {
        let id: ID
        let name: String.LocalizationValue
        let motto: String.LocalizationValue
        let palette: Palette
        let type: TypeStyle
        let corners: Corners
        let motion: Motion
        let glyphs: GlyphSet
        let surface: Surface
        let titleBar: TitleBar
        let scheme: ColorScheme?
        let drawing: any Drawing.Type

        init(
            id: ID, name: String.LocalizationValue, motto: String.LocalizationValue, palette: Palette, type: TypeStyle, corners: Corners, motion: Motion, glyphs: GlyphSet, surface: Surface,
            titleBar: TitleBar, scheme: ColorScheme?, drawing: any Drawing.Type
        ) {
            (self.id, self.name, self.motto) = (id, name, motto)
            (self.palette, self.type, self.corners, self.motion) = (palette, type, corners, motion)
            (self.glyphs, self.surface, self.titleBar, self.scheme, self.drawing) = (glyphs, surface, titleBar, scheme, drawing)
        }
    }
}

public extension Look {
    /// One that is gone, such as in an activity that an older version started, becomes the first.
    static func named(_ id: ID) -> Look { all.first { $0.id == id } ?? .altimeter }
}

extension Look: Equatable {
    /// Two looks of one name differ only in how calm they are.
    public static func == (one: Look, other: Look) -> Bool { one.id == other.id && one.motion == other.motion }
}

/// Who draws "Freefall" and the buttons of the history and the settings at the top of the screen.
public enum TitleBar: Hashable, Sendable {
    /// iOS, in its own bar.
    case system
    /// The look, which has to place `HomeParts.wordmark` and `HomeParts.corner` itself.
    case own
}

public extension EnvironmentValues {
    @Entry internal(set) var look = Look.altimeter
    /// The family the owner chose over the one of the look.
    @Entry internal(set) var family: Family?
    /// Shown but not used, as in the settings: nothing scrolls, nothing can be typed, and glass is only hinted at.
    @Entry internal(set) var isPicture = false
}
