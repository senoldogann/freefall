import SwiftUI

/// How things are, in a sign and one sentence. In a group of its own it is a notice, among rows it explains one.
public struct StatusLine: View {
    public enum Tone: Hashable, Sendable {
        /// Good to know.
        case calm
        /// The owner should see to it.
        case urgent
    }

    private let glyph: Glyph
    private let text: String
    private let tone: Tone
    @Environment(\.dynamicTypeSize) private var textSize

    public init(_ glyph: Glyph, _ text: String, tone: Tone) {
        self.glyph = glyph
        self.text = text
        self.tone = tone
    }

    public var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: PageMetrics.gap) {
            // as wide as in the rows, so that all words of a group begin on one line
            Sign(glyph).typeset(\.detail).capped(\.detail).frame(width: textSize.isAccessibilitySize ? nil : PageMetrics.signWidth(at: textSize))
            PageText(text, \.detail).frame(maxWidth: .infinity, alignment: .leading)
        }
        .typeset(\.detail)
        .foregroundStyle(tone == .urgent ? .warning : .soft)
        .padding(.horizontal, PageMetrics.inset)
        .padding(.vertical, 14)
        .accessibilityElement(children: .combine)
        .containerValue(\.hasSign, true)
    }
}

/// The most important thing of a page, once at its top: a large sign, a few words, one sentence. It is the first row of a
/// `PageGroup`, and others may follow below it.
public struct HeroRow: View {
    private let label: HeroLabel

    public init(_ glyph: Glyph, title: String, detail: String, tone: StatusLine.Tone) {
        label = HeroLabel(glyph, title: title, detail: detail, tone: tone)
    }

    public var body: some View { RowFrame { label } end: { EmptyView() } }
}

/// What is in it, for a `LinkRow(to:)` that leads somewhere.
public struct HeroLabel: View {
    private let glyph: Glyph
    private let title: String
    private let detail: String
    private let tone: StatusLine.Tone
    @Environment(\.look) private var look
    @Environment(\.dynamicTypeSize) private var textSize

    public init(_ glyph: Glyph, title: String, detail: String, tone: StatusLine.Tone) {
        self.glyph = glyph
        self.title = title
        self.detail = detail
        self.tone = tone
    }

    public var body: some View {
        // very large words need the whole width
        let layout = textSize.isAccessibilitySize ? AnyLayout(VStackLayout(alignment: .leading, spacing: 12)) : AnyLayout(HStackLayout(spacing: 14))
        layout {
            Sign(glyph)
                .typeset(\.question)
                .dynamicTypeSize(.large)
                .foregroundStyle(tone == .urgent ? .onBadge : .ink)
                .frame(width: 52, height: 52)
                .background(tone == .urgent ? .badge : .quiet, in: look.corners[\.button])
            VStack(alignment: .leading, spacing: 2) {
                PageText(title, \.heading)
                PageText(detail, \.detail).foregroundStyle(.soft)
            }
            .fixedSize(horizontal: false, vertical: true)
        }
        .padding(.vertical, 6)
        .accessibilityElement(children: .combine)
    }
}

/// The one button of a page that does the thing. It stands between groups, not in one.
public struct MainButton: View {
    private let title: String
    private let action: () -> Void
    @Environment(\.look) private var look
    @Environment(\.isEnabled) private var isEnabled

    public init(_ title: String, action: @escaping () -> Void) {
        self.title = title
        self.action = action
    }

    public var body: some View {
        Button(action: action) {
            PageText(title, \.heading)
                .multilineTextAlignment(.center)
                // faded, its words would be as pale as its ground
                .foregroundStyle(isEnabled ? .onDeep : .soft)
                .padding(.horizontal, PageMetrics.inset)
                .padding(.vertical, 12)
                .frame(maxWidth: .infinity, minHeight: PageMetrics.rowHeight)
                .background(isEnabled ? .deep : .quiet, in: look.corners[\.button])
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
    }
}
