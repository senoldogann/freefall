import SwiftUI

/// Rows that belong together, on one card with hairlines between them. The header is two or three words; a note is one short
/// sentence, only where a choice has a consequence.
public struct PageGroup<Rows: View>: View {
    private let header: String?
    private let note: String?
    private let rows: Rows

    public init(@ViewBuilder rows: () -> Rows) {
        (header, note) = (nil, nil)
        self.rows = rows()
    }

    public init(_ header: String?, @ViewBuilder rows: () -> Rows) {
        (self.header, note) = (header, nil)
        self.rows = rows()
    }

    public init(_ header: String?, note: String?, @ViewBuilder rows: () -> Rows) {
        (self.header, self.note) = (header, note)
        self.rows = rows()
    }

    public var body: some View {
        Titled(header: header, note: note) {
            VStack(spacing: 0) {
                Group(subviews: rows) { rows in
                    ForEach(rows) { row in
                        if row.id != rows.first?.id { Hairline(isBelowSign: row.containerValues.hasSign) }
                        row
                    }
                }
            }
        }
    }
}

/// The same for hundreds of rows, of which only those on the screen are made.
public struct LongGroup<Item: Identifiable, Row: View>: View {
    private let header: String?
    private let items: [Item]
    private let row: (Item) -> Row

    public init(_ header: String?, _ items: [Item], @ViewBuilder row: @escaping (Item) -> Row) {
        self.header = header
        self.items = items
        self.row = row
    }

    public var body: some View {
        Titled(header: header, note: nil) {
            LazyVStack(spacing: 0) {
                ForEach(items) { item in
                    VStack(spacing: 0) {
                        if item.id != items.first?.id { Hairline(isBelowSign: false) }
                        row(item)
                    }
                }
            }
        }
    }
}

/// Words on the ground of the page instead of rows: what is here as long as there is nothing.
public struct PageNote: View {
    private let text: String

    public init(_ text: String) { self.text = text }

    public var body: some View {
        PageText(text, \.body).foregroundStyle(.soft).padding(.horizontal, PageMetrics.inset)
    }
}

private struct Titled<Card: View>: View {
    let header: String?
    let note: String?
    @ViewBuilder let card: Card

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let header {
                PageText(header, \.label).foregroundStyle(.soft).accessibilityAddTraits(.isHeader).padding(.horizontal, PageMetrics.inset)
            }
            card.frame(maxWidth: .infinity, alignment: .leading).modifier(OnCard())
            if let note {
                PageText(note, \.detail).foregroundStyle(.soft).padding(.horizontal, PageMetrics.inset)
            }
        }
    }
}

/// The card of a group. A look made of glass has none here: on one colour there is nothing for glass to show.
private struct OnCard: ViewModifier {
    @Environment(\.look) private var look

    func body(content: Content) -> some View {
        let shape = look.corners[\.card]
        content
            .background(.card)
            .clipShape(shape)
            .overlay { if look.surface == .solid { shape.strokeBorder(.line, lineWidth: 1).allowsHitTesting(false) } }
    }
}

private struct Hairline: View {
    let isBelowSign: Bool
    @Environment(\.dynamicTypeSize) private var textSize
    @Environment(\.displayScale) private var scale

    var body: some View {
        let isIndented = isBelowSign && !textSize.isAccessibilitySize
        Rectangle()
            .fill(.line)
            .frame(height: 1 / scale)
            .padding(.leading, PageMetrics.inset + (isIndented ? PageMetrics.signWidth(at: textSize) + PageMetrics.gap : 0))
            .padding(.trailing, PageMetrics.inset)
            .accessibilityHidden(true)
    }
}

extension ContainerValues {
    /// Whether the words of a row stand behind a sign, and the line above it, too.
    @Entry var hasSign = false
}
