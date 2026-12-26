import SwiftUI

/// The first letter of a login, or a sign, on a small plate.
struct VaultTile: View {
    let entry: VaultEntry
    @Environment(\.look) private var look

    var body: some View {
        Group {
            if let glyph = entry.glyph { Sign(glyph) } else { Text(entry.name.prefix(1)) }
        }
        .typeset(\.heading)
        .dynamicTypeSize(.large)
        .foregroundStyle(.signalText)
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
                    if !textSize.isAccessibilitySize { VaultTile(entry: entry) }
                    RowFace(label)
                }
            } end: {
                Sign(.forward).typeset(\.detail).foregroundStyle(.soft)
            }
        }
        .buttonStyle(RowStyle())
        .containerValue(\.hasSign, false)
    }

    private var label: RowLabel {
        let label = RowLabel(entry.name).detail(entry.detail?.breakingAtDots)
        return switch entry.step {
        // what is used without him must not look like the rest
        case .planned: label.urgent(VaultStep.planned.title)
        case .face: label.value(VaultStep.face.title)
        case nil: label
        }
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
    let isFirst: Bool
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
            Text("Her ödemede sorar").typeset(\.detail).opacity(0.85)
        }
        .lineLimit(1)
        .foregroundStyle(isFirst ? AnyShapeStyle(.onDeep) : AnyShapeStyle(.ink))
        .padding(16)
        .frame(maxWidth: .infinity)
        .frame(height: 122)
        .background(isFirst ? AnyShapeStyle(.deep) : AnyShapeStyle(.card), in: shape)
        .overlay { if !isFirst { shape.strokeBorder(.line, lineWidth: 1) } }
        .dynamicTypeSize(...DynamicTypeSize.xLarge)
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
