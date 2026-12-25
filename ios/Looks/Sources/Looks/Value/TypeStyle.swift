import SwiftUI

/// How one kind of text is set: the family, the place in the type scale of iOS and the weight.
public struct Cut: Hashable, Sendable {
    public private(set) var family: Family
    public private(set) var style: Font.TextStyle
    public private(set) var weight: Font.Weight
    public private(set) var width = Font.Width.standard
    /// Extra room between the letters, in points.
    public private(set) var tracking: CGFloat = 0
    public private(set) var isUppercase = false

    public init(_ family: Family, _ style: Font.TextStyle, _ weight: Font.Weight) {
        self.family = family
        self.style = style
        self.weight = weight
    }

    /// Only San Francisco comes in widths; other families stay as they are.
    public func width(_ width: Font.Width) -> Cut { changed { $0.width = width } }
    public func tracked(_ points: CGFloat) -> Cut { changed { $0.tracking = points } }
    public func uppercased() -> Cut { changed { $0.isUppercase = true } }

    private func changed(_ change: (inout Cut) -> Void) -> Cut {
        var copy = self
        change(&copy)
        return copy
    }
}

/// The type of a look by what it is for. In views: `.typeset(\.sentence)`.
public struct TypeStyle: Hashable, Sendable {
    /// "Freefall" at the top.
    public let wordmark: Cut
    /// What is going on, above the sentence.
    public let state: Cut
    /// What the owner said, or what came of it. The largest text while nothing is asked.
    public let sentence: Cut
    /// A question that waits for the owner, and below it whom it is about.
    public let question: Cut
    public let place: Cut
    /// Titles of cards, and what buttons say.
    public let heading: Cut
    public let body: Cut
    /// What matters less.
    public let detail: Cut
    /// Small headings and chips.
    public let label: Cut
    /// Time that counts down.
    public let number: Cut
}

extension TypeStyle {
    /// The usual sizes and weights in one family for reading and one for what stands out, which may be the same.
    static func usual(reading: Family, display: Family) -> TypeStyle {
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
