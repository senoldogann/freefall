import SwiftUI

/// Four signs that stand in for the usual first sentences. A look places them in its own geometry.
struct QuickKeys: View {
    let parts: HomeParts

    var body: some View {
        EmptyView()
    }

    static let items: [(glyph: Glyph, title: String, request: String?)] = [
        (.clock, "Saat kaç", "saat kaç"),
        (.alarm, "Alarm kur", "Alarm kur"),
        (.weather, "Hava nasıl", "Hava nasıl"),
        (.keyboard, "Yaz", nil),
    ]
}

/// One of those signs, large enough for a thumb, with a name for VoiceOver.
struct QuickKey: View {
    let glyph: Glyph
    let title: String
    let action: () -> Void
    var prominent = false
    @Environment(\.look) private var look

    var body: some View {
        Button(action: action) {
            Label { Text(title) } icon: { Sign(glyph) }
                .labelStyle(.iconOnly)
                .typeset(\.heading)
                .foregroundStyle(prominent ? .onSignal : .ink)
                .frame(minWidth: 52, minHeight: 52)
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(title)
        .accessibilityHint(glyph == .keyboard ? "Yazı alanını açar" : "Sorar")
    }
}

extension HomeParts {
    /// The four signs, each as a button. `shape` is how the look draws the key around the sign.
    @ViewBuilder
    func quickKey(_ item: (glyph: Glyph, title: String, request: String?), prominent: Bool = false) -> some View {
        QuickKey(glyph: item.glyph, title: item.title, action: {
            if let request = item.request { ask(request) } else { focusWriting() }
        }, prominent: prominent)
    }
}
