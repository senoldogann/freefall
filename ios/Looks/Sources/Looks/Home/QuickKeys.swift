import SwiftUI

/// What an icon-first look asks with one sign, where others show sentences to choose from.
struct QuickRequest: Identifiable {
    let glyph: Glyph
    /// One word for it, under the sign.
    let name: String
    let title: String
    /// Nothing for the sign that opens the keyboard.
    let sentence: String?

    var id: String { title }

    static let usual = [
        QuickRequest(glyph: .clock, name: "Saat", title: "Saat kaç", sentence: "saat kaç"),
        QuickRequest(glyph: .alarm, name: "Alarm", title: "Alarm kur", sentence: "Alarm kur"),
        QuickRequest(glyph: .weather, name: "Hava", title: "Hava nasıl", sentence: "Hava nasıl"),
        QuickRequest(glyph: .keyboard, name: "Yaz", title: "Yaz", sentence: nil),
    ]
}

extension HomeParts {
    /// One of the four signs as a button, large enough for a thumb, with a name for VoiceOver. The look draws the key around it.
    func quickKey(_ key: QuickRequest, size: CGFloat) -> some View {
        pressing(key) { Sign(key.glyph).typeset(Self.sign).frame(width: size, height: size) }
    }

    /// The same with its name below the sign, as wide as there is room.
    func namedKey(_ key: QuickRequest) -> some View {
        pressing(key) {
            VStack(spacing: 5) {
                Sign(key.glyph).typeset(Self.sign).frame(height: 28)
                Text(key.name).typeset(\.detail).foregroundStyle(.soft).lineLimit(1).minimumScaleFactor(0.7)
            }
            .padding(.vertical, 9)
            .frame(maxWidth: .infinity, minHeight: 66)
        }
    }

    /// The same with its name beside the sign.
    func wideKey(_ key: QuickRequest) -> some View {
        pressing(key) {
            HStack(spacing: 12) {
                Sign(key.glyph).typeset(Self.sign)
                Text(key.name).typeset(\.heading).lineLimit(1).minimumScaleFactor(0.7)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 18)
            .frame(maxWidth: .infinity, minHeight: 64)
        }
    }

    private static let sign = Cut(.sanFrancisco, .title2, .semibold)

    private func pressing(_ key: QuickRequest, @ViewBuilder label: () -> some View) -> some View {
        Button {
            if let sentence = key.sentence { actions.ask(sentence) } else { writing.request() }
        } label: {
            label().foregroundStyle(.ink).contentShape(.rect)
        }
        .buttonStyle(.plain)
        // four of them stand next to each other, also where letters are at their largest
        .dynamicTypeSize(...DynamicTypeSize.accessibility1)
        .accessibilityLabel(key.title)
        .accessibilityHint(key.sentence == nil ? "Yazı alanını açar" : "Sorar")
    }
}
