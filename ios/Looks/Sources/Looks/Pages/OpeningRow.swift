import SwiftUI

/// A row that opens below itself. Which one of a group is open, the page keeps, so that opening one closes the other.
public struct OpeningRow<Inside: View>: View {
    private let label: RowLabel
    private let isOpen: Bool
    private let toggle: () -> Void
    private let inside: Inside
    @Environment(\.accessibilityReduceMotion) private var isStill

    public init(_ label: RowLabel, isOpen: Bool, toggle: @escaping () -> Void, @ViewBuilder inside: () -> Inside) {
        self.label = label
        self.isOpen = isOpen
        self.toggle = toggle
        self.inside = inside()
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Button { withAnimation(isStill ? nil : .snappy(duration: 0.25), toggle) } label: {
                RowFrame { RowFace(label) } end: {
                    Sign(.forward).typeset(\.detail).foregroundStyle(.soft).rotationEffect(.degrees(isOpen ? 90 : 0))
                }
            }
            .buttonStyle(RowStyle())
            .accessibilityValue(isOpen ? localized("Açık") : localized("Kapalı"))
            if isOpen { inside.padding(.bottom, 8).transition(.opacity) }
        }
        .containerValue(\.hasSign, label.glyph != nil)
    }
}

/// What to do one after the other, on a line that begins under the sign of the row above.
public struct StepList: View {
    private let steps: [String]
    @Environment(\.dynamicTypeSize) private var textSize

    public init(_ steps: [String]) { self.steps = steps }

    public var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(steps.enumerated()), id: \.offset) { index, step in
                HStack(alignment: .top, spacing: PageMetrics.gap) {
                    Mark(isLast: index == steps.count - 1).frame(width: textSize.isAccessibilitySize ? 14 : PageMetrics.signWidth(at: textSize))
                    PageText(step, \.body).frame(maxWidth: .infinity, alignment: .leading).padding(.bottom, 12)
                }
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(localized("Adım \(index + 1): \(step)"))
            }
        }
        .padding(.horizontal, PageMetrics.inset)
        .padding(.top, 4)
    }

    /// A dot in the middle of the first line, and the way to the next one.
    private struct Mark: View {
        let isLast: Bool

        var body: some View {
            Text(verbatim: " ").typeset(\.body)
                .frame(maxWidth: .infinity)
                .overlay { Circle().fill(.signalText).frame(width: 8, height: 8) }
                .anchorPreference(key: DotKey.self, value: .center) { $0 }
                .frame(maxHeight: .infinity, alignment: .top)
                .backgroundPreferenceValue(DotKey.self) { dot in
                    GeometryReader { room in
                        if let dot, !isLast {
                            let middle = room[dot]
                            Rectangle().fill(.line).frame(width: 2, height: room.size.height - 16).position(x: middle.x, y: middle.y + room.size.height / 2)
                        }
                    }
                }
        }
    }

    private struct DotKey: PreferenceKey {
        static var defaultValue: Anchor<CGPoint>? { nil }
        static func reduce(value: inout Anchor<CGPoint>?, nextValue: () -> Anchor<CGPoint>?) { value = value ?? nextValue() }
    }
}

/// A sentence that belongs to the steps above it, under their words.
public struct StepNote: View {
    private let text: String
    @Environment(\.dynamicTypeSize) private var textSize

    public init(_ text: String) { self.text = text }

    public var body: some View {
        PageText(text, \.detail)
            .foregroundStyle(.soft)
            .padding(.leading, textSize.isAccessibilitySize ? 0 : PageMetrics.signWidth(at: textSize) + PageMetrics.gap)
            .padding(.horizontal, PageMetrics.inset)
            .padding(.bottom, 8)
    }
}

/// Something that is needed and there: its value and a check.
public struct DoneRow: View {
    private let label: RowLabel

    public init(_ label: RowLabel) { self.label = label }

    public var body: some View {
        RowFrame { RowFace(label) } end: { Sign(.check).foregroundStyle(.signalText).accessibilityHidden(true) }
            .accessibilityElement(children: .combine)
            .containerValue(\.hasSign, label.glyph != nil)
    }
}
