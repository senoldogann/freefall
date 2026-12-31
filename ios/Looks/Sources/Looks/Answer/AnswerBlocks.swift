import SwiftUI

/// The rows, the lists and the prose of an answer, below each other.
struct AnswerBlocks: View {
    let blocks: [Answer.Block]

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            ForEach(Array(blocks.enumerated()), id: \.offset) { _, block in
                switch block {
                case let .heading(text): Text(text.begun).typeset(\.label).foregroundStyle(.soft).accessibilityAddTraits(.isHeader).padding(.bottom, -10).wholeInSightWithNext()
                case let .rows(rows): AnswerTable(rows: rows)
                case let .prose(text): Text(text).typeset(\.body).lineSpacing(5).fixedSize(horizontal: false, vertical: true).wholeInSight()
                case let .text(text): Text(text).typeset(\.body).lineSpacing(5).fixedSize(horizontal: false, vertical: true).wholeInSight()
                case let .points(points): AnswerPoints(points: points)
                case let .table(table): AnswerGrid(table: table)
                case let .code(text): Text(text).typeset(Cut(.mono, .callout, .regular)).fixedSize(horizontal: false, vertical: true).wholeInSight()
                }
            }
        }
        .multilineTextAlignment(.leading)
        .frame(maxWidth: .infinity, alignment: .leading)
        // one paragraph alone can be taken along, too
        .textSelection(.enabled)
    }
}

/// Rows that belong together. What stands on the left is as wide in all of them.
private struct AnswerTable: View {
    let rows: [Answer.Row]
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        let hasLead = rows.contains { $0.lead != nil }, widest = Self.widest(rows.compactMap(\.lead))
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(rows.enumerated()), id: \.offset) { index, row in
                VStack(alignment: .leading, spacing: 0) {
                    if index == 0 { Hairline() }
                    Group {
                        // very large words need the whole width
                        if textSize.isAccessibilitySize { tall(row) } else { wide(row, hasLead: hasLead, widest: widest) }
                    }
                    .accessibilityElement(children: .combine)
                    Hairline()
                }
                .wholeInSight()
            }
        }
    }

    private func tall(_ row: Answer.Row) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            if let lead = row.lead { MeasureText(measure: lead.bare) } else if let sign = row.sign { TopicSign(topic: sign) }
            AnswerWords(row: row)
            if let trail = row.trail { MeasureText(measure: trail).foregroundStyle(.signalText) }
        }
        .padding(.vertical, 12)
    }

    private func wide(_ row: Answer.Row, hasLead: Bool, widest: [Measure]) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            if hasLead {
                ZStack(alignment: .leadingFirstTextBaseline) {
                    ForEach(widest, id: \.self) { MeasureText(measure: $0).hidden() }
                    if let lead = row.lead { MeasureText(measure: lead.bare) } else if let sign = row.sign { TopicSign(topic: sign) }
                }
                .fixedSize()
                .padding(.trailing, 2)
            }
            AnswerWords(row: row).frame(maxWidth: .infinity, alignment: .leading)
            if let trail = row.trail { MeasureText(measure: trail).foregroundStyle(.signalText).fixedSize() }
        }
        .padding(.vertical, 11)
    }

    /// The few that may be the widest, so that not every row has to measure all of them. Which one it is depends on the letters.
    private static func widest(_ leads: [Measure]) -> [Measure] {
        let leads = Set(leads.map(\.bare))
        return Array(Set(leads.sorted { ($0.before.count, $0.text) > ($1.before.count, $1.text) }.prefix(2) + leads.sorted { ($0.number + $0.after).count > ($1.number + $1.after).count }.prefix(3)))
    }
}

/// The points of a list, with their marks beside them.
private struct AnswerPoints: View {
    let points: [Markdown.Point]

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            ForEach(Array(points.enumerated()), id: \.offset) { _, point in
                HStack(alignment: .firstTextBaseline, spacing: 10) {
                    Text(point.mark).monospacedDigit().foregroundStyle(.signalText)
                    Text(point.text).lineSpacing(5).frame(maxWidth: .infinity, alignment: .leading)
                }
                .typeset(\.body)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.leading, CGFloat(point.depth) * 18)
                .accessibilityElement(children: .combine)
                .wholeInSight()
            }
        }
    }
}

/// A table with columns. What does not fit beside each other is drawn into sight.
private struct AnswerGrid: View {
    let table: Markdown.Table
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        // columns of very large words would have one word in each line
        if textSize.isAccessibilitySize { AnswerPoints(points: table.points) } else { grid }
    }

    private var grid: some View {
        ScrollView(.horizontal) {
            Grid(alignment: .topLeading, horizontalSpacing: 18, verticalSpacing: 11) {
                GridRow {
                    ForEach(Array(table.names.enumerated()), id: \.offset) { _, name in Column { Text(name).typeset(\.label) } }
                }
                .foregroundStyle(.soft)
                .accessibilityHidden(true)
                ForEach(Array(zip(table.rows, table.points).enumerated()), id: \.offset) { _, row in
                    Hairline().gridCellUnsizedAxes(.horizontal)
                    GridRow {
                        ForEach(Array(row.0.enumerated()), id: \.offset) { at, cell in Column { Text(cell).typeset(at == 0 ? \.heading : \.body) } }
                    }
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel(row.1.text.plain)
                }
            }
        }
        .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
        .wholeInSight()
    }
}

/// As wide as its words, and at most so wide that two of them stand beside each other; then the words go on below.
private struct Column: Layout {
    private static let widest: CGFloat = 168

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        guard let words = subviews.first else { return .zero }
        return words.sizeThatFits(ProposedViewSize(width: min(words.sizeThatFits(.unspecified).width, Self.widest), height: nil))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews.first?.place(at: bounds.origin, proposal: ProposedViewSize(width: min(bounds.width, Self.widest), height: nil))
    }
}

/// Stands where other rows have their time.
private struct TopicSign: View {
    let topic: Answer.Topic

    var body: some View {
        Sign(topic == .weather ? .weather : .place)
            .typeset(\.place)
            .foregroundStyle(.soft)
            .accessibilityElement()
            .accessibilityLabel(topic == .weather ? localized("Hava") : localized("Yol"))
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

extension Measure {
    private static let ending = Pattern(/['’]\p{L}+$/)

    /// As it stands in a column of times: "09.30" of "09.30'da". In a sentence it needs the ending, here it only gets in the way.
    var bare: Measure {
        // a table asks this of every row each time it is drawn, and most have no ending to take off
        let withoutEnding = { (text: String) in text.unicodeScalars.contains { $0 == "'" || $0 == "’" } ? Self.ending.removed(from: text) : text }
        return Measure(kind: kind, before: withoutEnding(before), number: number, after: withoutEnding(after))
    }
}

extension String {
    /// With a capital letter, because it begins a line now. Names such as iPhone keep theirs.
    var begun: String {
        guard let first, first.isLowercase, prefix(while: { !$0.isWhitespace }).allSatisfy({ !$0.isUppercase }) else { return self }
        return String(first).uppercased(with: Language.now.locale) + dropFirst()
    }

    /// Set so that a line never ends within "En yüksek 2°", and every sentence begins on its own. Only for few and large letters.
    var set: String {
        Prose.sentences(of: self).map { sentence in
            // a sentence that is a list has no measures of its own
            Prose.parts(of: sentence, at: [","]).map { part in
                Measure.ending(Prose.withoutPoint(part)) != nil && part.count <= 16 ? part.replacing(" ", with: "\u{A0}") : part
            }
            .joined(separator: ", ")
        }
        .joined(separator: "\n")
    }
}
