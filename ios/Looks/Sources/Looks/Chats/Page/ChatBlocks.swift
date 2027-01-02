import SwiftUI

/// An answer, also while it is written. Of all its blocks only those are worked out again that have changed.
struct ChatBlocks: View {
    let shown: [Reveal.Shown]

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(shown) { ChatBlockView(block: $0.block, arrivals: $0.arrivals).equatable() }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        // one paragraph alone can be taken along, too
        .textSelection(.enabled)
    }
}

/// One block with the room around it.
private struct ChatBlockView: View, Equatable {
    let block: ChatBlock
    let arrivals: [Arrival]
    @Environment(\.look) private var look
    @Environment(\.chatScale) private var scale

    nonisolated static func == (one: ChatBlockView, other: ChatBlockView) -> Bool { one.block == other.block && one.arrivals == other.arrivals }

    var body: some View {
        content
            .padding(.top, block.id == 0 ? 0 : above)
            .fixedSize(horizontal: false, vertical: true)
    }

    @ViewBuilder
    private var content: some View {
        switch block.content {
        case let .heading(text): FadingText(text: AttributedString(text), arrivals: arrivals).chat(.strong).accessibilityAddTraits(.isHeader)
        case let .text(text): FadingText(text: text, arrivals: arrivals).chat(.answer)
        case let .points(points): ForEach(Array(points.enumerated()), id: \.offset) { ChatPoint(point: $0.element, arrivals: arrivals) }
        case let .code(text):
            FadingText(text: AttributedString(text), arrivals: arrivals)
                .chatCode()
                .padding(12)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(.card, in: look.corners[\.chip])
                .padding(.bottom, 4)
        case let .table(table): ChatTable(table: table).padding(.bottom, 4)
        }
    }

    private var above: CGFloat {
        switch block.content {
        case .heading: 16
        case .points: 4
        case .code, .table: 12
        case .text: 9
        }
    }
}

private struct ChatPoint: View {
    let point: Markdown.Point
    let arrivals: [Arrival]
    @Environment(\.chatScale) private var scale

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Text(point.mark).monospacedDigit().foregroundStyle(.soft).frame(minWidth: 14 * scale, alignment: point.mark == "•" ? .center : .trailing)
            FadingText(text: point.text, arrivals: arrivals).frame(maxWidth: .infinity, alignment: .leading)
        }
        .chat(.answer)
        .padding(.leading, CGFloat(point.depth) * 18)
        .accessibilityElement(children: .combine)
    }
}

/// A table with columns. What does not fit beside each other is drawn into sight; very large letters get points instead.
private struct ChatTable: View {
    let table: Markdown.Table
    @Environment(\.look) private var look
    @Environment(\.isChatTall) private var isTall

    var body: some View {
        if isTall {
            VStack(alignment: .leading, spacing: 8) { ForEach(Array(table.points.enumerated()), id: \.offset) { ChatPoint(point: $0.element, arrivals: []) } }
        } else {
            grid
        }
    }

    private var grid: some View {
        ScrollView(.horizontal) {
            Grid(alignment: .topLeading, horizontalSpacing: 0, verticalSpacing: 0) {
                GridRow { cells(table.names, .fold) }.foregroundStyle(.soft).accessibilityHidden(true)
                ForEach(Array(zip(table.rows, table.points).enumerated()), id: \.offset) { _, row in
                    ChatHairline().gridCellUnsizedAxes(.horizontal)
                    GridRow { cells(row.0, .step) }.accessibilityElement(children: .ignore).accessibilityLabel(row.1.text.plain)
                }
            }
            .background(.card, in: look.corners[\.chip])
        }
        .scrollIndicators(.hidden)
        .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
    }

    private func cells(_ texts: [AttributedString], _ cut: ChatCut) -> some View {
        ForEach(Array(texts.enumerated()), id: \.offset) { _, text in
            // an empty cell is as high as the others
            Column { text.characters.isEmpty ? Text(verbatim: " ") : Text(text) }.chat(cut).padding(.horizontal, 10).padding(.vertical, 7)
        }
    }
}

/// Text whose newest words fade in. The text itself is laid out only when it changes; what fades is only drawn again.
struct FadingText: View {
    let text: AttributedString
    let arrivals: [Arrival]
    @Environment(\.frozenTime) private var frozenTime

    var body: some View {
        // Every clock on a page is asked at every tick of any of them, so a text has one only as long as it needs it: with one for each text a word took 10 to 17 ms.
        if arrivals.isEmpty || frozenTime != nil {
            Text(text)
        } else {
            // as often as in T3 Code
            TimelineView(.animation(minimumInterval: 1 / 60)) { timeline in Text(text).textRenderer(Fading(arrivals: arrivals, time: Clock.seconds(at: timeline.date))) }
        }
    }
}

private struct Fading: TextRenderer {
    let arrivals: [Arrival]
    let time: Double

    func draw(layout: Text.Layout, in context: inout GraphicsContext) {
        guard let oldest = arrivals.map(\.start).min(), let first = layout.first?.first?.characterIndices.first else {
            for line in layout { context.draw(line) }
            return
        }
        for line in layout {
            guard let last = line.last?.characterIndices.max(), first.distance(to: last) >= oldest else {
                context.draw(line)
                continue
            }
            for run in line {
                for letter in run {
                    var faded = context
                    faded.opacity = opacity(at: letter.characterIndices.first.map { first.distance(to: $0) } ?? 0)
                    faded.draw(letter)
                }
            }
        }
    }

    private func opacity(at place: Int) -> Double { arrivals.last { $0.start <= place }?.opacity(at: time) ?? 1 }
}
