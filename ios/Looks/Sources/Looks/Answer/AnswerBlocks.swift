import SwiftUI

/// The rows, the lists and the prose of an answer, below each other.
struct AnswerBlocks: View {
    let blocks: [Answer.Block]

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            ForEach(Array(blocks.enumerated()), id: \.offset) { _, block in
                switch block {
                case let .heading(text): Text(text.begun).typeset(\.label).foregroundStyle(.soft).accessibilityAddTraits(.isHeader).padding(.bottom, -10)
                case let .rows(rows): AnswerTable(rows: rows)
                case let .prose(text): Text(text).typeset(\.body).lineSpacing(5).fixedSize(horizontal: false, vertical: true)
                }
            }
        }
        .multilineTextAlignment(.leading)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// Rows that belong together. What stands on the left is as wide in all of them.
private struct AnswerTable: View {
    let rows: [Answer.Row]
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        if textSize.isAccessibilitySize {
            // very large words need the whole width
            VStack(alignment: .leading, spacing: 0) {
                Hairline()
                ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                    VStack(alignment: .leading, spacing: 4) {
                        if let lead = row.lead { MeasureText(measure: lead) }
                        AnswerWords(row: row)
                        if let trail = row.trail { MeasureText(measure: trail).foregroundStyle(.signalText) }
                    }
                    .padding(.vertical, 12)
                    .accessibilityElement(children: .combine)
                    Hairline()
                }
            }
        } else {
            let hasLead = rows.contains { $0.lead != nil }
            Grid(alignment: .leadingFirstTextBaseline, horizontalSpacing: 14, verticalSpacing: 0) {
                Hairline()
                ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                    GridRow {
                        if hasLead {
                            if let lead = row.lead { MeasureText(measure: lead).fixedSize() } else { Text(verbatim: "") }
                        }
                        HStack(alignment: .firstTextBaseline, spacing: 12) {
                            AnswerWords(row: row).frame(maxWidth: .infinity, alignment: .leading)
                            if let trail = row.trail { MeasureText(measure: trail).foregroundStyle(.signalText).fixedSize() }
                        }
                    }
                    .padding(.vertical, 11)
                    .accessibilityElement(children: .combine)
                    Hairline()
                }
            }
        }
    }
}

private struct AnswerWords: View {
    let row: Answer.Row

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(row.title.begun).typeset(\.heading)
            if let detail = row.detail { Text(detail.begun).typeset(\.detail).foregroundStyle(.soft) }
        }
        .fixedSize(horizontal: false, vertical: true)
    }
}

/// The number large, and what belongs to it small beside it.
private struct MeasureText: View {
    let measure: Measure
    @Environment(\.look) private var look
    @Environment(\.lettering) private var lettering

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if !measure.before.isEmpty { Text(measure.before.begun).typeset(\.detail).foregroundStyle(.soft) }
            Text("\(Text(measure.number + sign).font(lettering.font(cut)))\(Text(unit).font(lettering.font(look.type.detail)))")
                .typeset(cut)
                .monospacedDigit()
        }
    }

    /// Of what is warm or cold one sees the number first of all.
    private var cut: Cut { Cut(family, measure.kind == .temperature ? .title : .title3, .semibold) }
    /// Numbers made of dots have to be large to be read.
    private var family: Family { look.type.number.family == .dots ? look.type.heading.family : look.type.number.family }
    /// "°" and the point after a number are a part of it.
    private var sign: String { isSign ? measure.after : "" }
    private var unit: String { isSign ? "" : measure.after }
    private var isSign: Bool { ["°", ".", ")"].contains(measure.after) }
}

private struct Hairline: View {
    @Environment(\.pixelLength) private var hair

    var body: some View { Rectangle().fill(.line).frame(height: max(hair, 0.75)).accessibilityHidden(true) }
}

extension String {
    /// With a capital letter, because it begins a line now. Names such as iPhone keep theirs.
    var begun: String {
        guard let first, first.isLowercase, prefix(while: { !$0.isWhitespace }).allSatisfy({ !$0.isUppercase }) else { return self }
        return String(first).uppercased(with: Locale(identifier: "tr_TR")) + dropFirst()
    }
}
