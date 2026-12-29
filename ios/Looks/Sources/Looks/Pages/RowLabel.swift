import SwiftUI

/// What a row says. A plain string is one, and the rest is added to it:
///
///     RowLabel("Beyin").sign(.brain).value("Claude")
///     RowLabel("Ela").detail("Sakin ve sıcak")
public struct RowLabel: Hashable, Sendable, ExpressibleByStringInterpolation {
    let title: String
    private(set) var glyph: Glyph?
    private(set) var value: String?
    private(set) var detail: String?
    private(set) var tone = Tone.plain
    /// Whether the second line says what is wrong.
    private(set) var isDetailWrong = false

    enum Tone: Hashable, Sendable { case plain, urgent, action }

    public init(_ title: String) { self.title = title }
    public init(stringLiteral title: String) { self.title = title }

    /// In front of the words. Either all rows of a group have one or none.
    public func sign(_ glyph: Glyph) -> RowLabel { changed { $0.glyph = glyph } }
    /// How it is at the moment, in a word or two.
    public func value(_ value: String?) -> RowLabel { changed { ($0.value, $0.tone) = (value, .plain) } }
    /// The same for something the owner should not overlook, such as full trust. It gets a warning sign and the colour of warnings.
    public func urgent(_ value: String) -> RowLabel { changed { ($0.value, $0.tone) = (value, .urgent) } }
    /// What a touch on a `ButtonRow` does, at its end: "İzin ver". The row itself then keeps the colour of what is read.
    public func action(_ name: String) -> RowLabel { changed { ($0.value, $0.tone) = (name, .action) } }
    /// A short second line.
    public func detail(_ detail: String?) -> RowLabel { changed { ($0.detail, $0.isDetailWrong) = (detail, false) } }
    /// A second line that says what is wrong, in the colour of warnings.
    public func wrong(_ detail: String) -> RowLabel { changed { ($0.detail, $0.isDetailWrong) = (detail, true) } }

    private func changed(_ change: (inout RowLabel) -> Void) -> RowLabel {
        var copy = self
        change(&copy)
        return copy
    }
}

/// Draws a label. The rows do it by themselves; this is for a row of one's own.
public struct RowFace: View {
    private let label: RowLabel
    /// Of a row that does something. Nil for the usual colours.
    private let tint: Ink?
    @Environment(\.dynamicTypeSize) private var textSize

    public init(_ label: RowLabel) { self.init(label, tint: nil) }

    init(_ label: RowLabel, tint: Ink?) {
        self.label = label
        self.tint = tint
    }

    public var body: some View {
        HStack(spacing: PageMetrics.gap) {
            // very large words need the room
            if let glyph = label.glyph, !textSize.isAccessibilitySize {
                Sign(glyph).foregroundStyle(tint ?? .soft).frame(width: PageMetrics.signWidth(at: textSize))
            }
            Group {
                if let value = label.value {
                    if textSize.isAccessibilitySize {
                        above(value)
                    } else {
                        ViewThatFits(in: .horizontal) {
                            before(value)
                            above(value)
                        }
                    }
                } else {
                    VStack(alignment: .leading, spacing: 2) {
                        title
                        detail
                    }
                }
            }
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    /// The value at the end, in the middle of the row. Only the first line has to fit beside it, the second one may break.
    private func before(_ value: String) -> some View {
        HStack(spacing: PageMetrics.gap) {
            VStack(alignment: .leading, spacing: 2) {
                Text(label.title).foregroundStyle(tint ?? .ink).lineLimit(1)
                detail.frame(minWidth: 0, idealWidth: 0, maxWidth: .infinity, alignment: .leading)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            stated { Text(value).typeset(manner).lineLimit(1) }.layoutPriority(1)
        }
    }

    /// The value below the name, where there is no room beside it.
    private func above(_ value: String) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            title
            // what can be done comes after all that there is to read
            if label.tone == .action { detail }
            stated { PageText(value, manner) }
            if label.tone != .action { detail }
        }
    }

    private var title: some View { PageText(label.title, \.body).foregroundStyle(tint ?? .ink) }

    @ViewBuilder
    private var detail: some View {
        if let detail = label.detail {
            if label.isDetailWrong {
                HStack(alignment: .firstTextBaseline, spacing: 6) {
                    Sign(.warning).typeset(\.detail).capped(\.detail)
                    PageText(detail, \.detail)
                }
                .foregroundStyle(.warning)
            } else {
                PageText(detail, \.detail).foregroundStyle(.soft)
            }
        }
    }

    /// What a touch does is told by its weight, too: in some looks its colour is that of the text.
    private var manner: KeyPath<TypeStyle, Cut> { label.tone == .action ? \.heading : \.body }

    private func stated(@ViewBuilder _ value: () -> some View) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 6) {
            if label.tone == .urgent { Sign(.warning).typeset(\.body).capped(\.body) }
            value()
        }
        .foregroundStyle(colour)
    }

    private var colour: Ink {
        switch label.tone {
        case .plain: .soft
        case .urgent: .warning
        case .action: .signalText
        }
    }
}
