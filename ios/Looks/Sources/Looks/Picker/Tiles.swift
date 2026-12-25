import SwiftUI

/// A family of letters, shown in itself. Nil is the one the look brings along.
struct FamilyTile: View {
    let family: Family?
    let isChosen: Bool
    let choose: () -> Void

    var body: some View {
        Tile(name: family?.name ?? "Görünüme göre", isChosen: isChosen, choose: choose) {
            Text(verbatim: "Yağış").typeset(\.question).lineLimit(1).environment(\.family, family)
        }
    }
}

/// A step of the text size, shown in itself.
struct SizeTile: View {
    let size: TextSize
    let isChosen: Bool
    let choose: () -> Void

    var body: some View {
        Tile(name: size.name, isChosen: isChosen, choose: choose) {
            if let step = size.step {
                Text(verbatim: "Aa").typeset(\.body).dynamicTypeSize(step)
            } else {
                Sign(.phone).typeset(\.question)
            }
        }
    }
}

private struct Tile<Sample: View>: View {
    let name: String
    let isChosen: Bool
    let choose: () -> Void
    @ViewBuilder let sample: Sample
    @Environment(\.look) private var look

    var body: some View {
        Button(action: choose) {
            VStack(spacing: 6) {
                sample.frame(minHeight: 40)
                Text(name).typeset(\.detail).foregroundStyle(isChosen ? .signalText : .soft).lineLimit(2).multilineTextAlignment(.center)
            }
            .padding(.horizontal, 6)
            .padding(.vertical, 12)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .modifier(OnPage())
        .overlay { if isChosen { look.corners[\.button].strokeBorder(.signal, lineWidth: 3) } }
        .accessibilityLabel(name)
        .accessibilityAddTraits(isChosen ? .isSelected : [])
    }
}
