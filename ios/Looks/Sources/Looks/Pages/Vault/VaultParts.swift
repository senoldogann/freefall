import SwiftUI

/// The first letter of a login on a small plate.
struct VaultTile: View {
    let entry: VaultEntry
    @Environment(\.look) private var look

    var body: some View {
        Text(entry.name.prefix(1))
        .typeset(\.heading)
        .dynamicTypeSize(.large)
        .foregroundStyle(.soft)
        .frame(width: 38, height: 38)
        .background(.quiet, in: Plate(radius: min(look.corners.button, 11), style: look.corners.style, inset: 0))
        .accessibilityHidden(true)
    }
}

/// One entry: what it is called, where it belongs and how freely it is used.
struct VaultRow: View {
    let entry: VaultEntry
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        Button {} label: {
            RowFrame {
                HStack(spacing: PageMetrics.gap) {
                    if entry.glyph == nil, !textSize.isAccessibilitySize { VaultTile(entry: entry) }
                    RowFace(label)
                }
            } end: {
                Sign(.forward).typeset(\.detail).foregroundStyle(.soft)
            }
        }
        .buttonStyle(RowStyle())
        .containerValue(\.hasSign, entry.glyph != nil)
    }

    private var label: RowLabel {
        let label = entry.glyph.map { RowLabel(entry.name).sign($0) } ?? RowLabel(entry.name)
        // what is used without him must not look like the rest; that he is asked for all others stands once below them
        return entry.step == .planned ? label.wrong(VaultStep.planned.title) : label.detail(entry.detail?.breakingAtDots)
    }
}

extension String {
    /// An address too long for its line is broken after a dot, not in the middle of a name.
    var breakingAtDots: String { replacing(".", with: ".\u{200B}") }
}

/// Something that was read or written for him, to be looked at and put right with a tap.
struct VaultFieldRow: View {
    let name: String
    let value: String

    var body: some View {
        Button {} label: { RowFrame { RowFace(RowLabel(name).value(value)) } end: { Sign(.pencil).typeset(\.detail).foregroundStyle(.signalText) } }
            .buttonStyle(RowStyle())
            .accessibilityHint("Düzeltir")
    }
}

/// A bank card as it lies in the vault: its name and its rule, no digit of it.
struct VaultCardFace: View {
    let entry: VaultEntry
    @Environment(\.look) private var look

    var body: some View {
        let shape = Plate(radius: min(look.corners.button, 18), style: look.corners.style, inset: 0)
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text(entry.name).typeset(\.heading)
                Spacer(minLength: 8)
                Sign(.card).typeset(\.heading)
            }
            Spacer(minLength: 12)
            Text(entry.detail ?? "").typeset(\.detail)
            Text("Her ödemede sorarım").typeset(\.detail).foregroundStyle(.soft)
        }
        .foregroundStyle(.ink)
        .padding(16)
        .frame(maxWidth: .infinity, minHeight: 122, alignment: .leading)
        .fixedSize(horizontal: false, vertical: true)
        .background(.card, in: shape)
        .overlay { shape.strokeBorder(.line, lineWidth: 1) }
        .accessibilityElement(children: .combine)
    }
}

/// Stands for the search field of iOS.
struct VaultSearch: View {
    @Environment(\.look) private var look

    var body: some View {
        HStack(spacing: 10) {
            Sign(.search)
            Text("Kasada ara")
            Spacer(minLength: 0)
        }
        .typeset(\.body)
        // as the field of iOS, it does not grow without end
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
        .foregroundStyle(.soft)
        .padding(.horizontal, 14)
        .frame(minHeight: 44)
        .background(.quiet, in: look.corners[\.chip])
    }
}
