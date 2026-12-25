import SwiftUI

/// What an icon-first look asks with one sign, where others show sentences to choose from.
struct QuickRequest: Identifiable {
    let glyph: Glyph
    let title: String
    /// Nothing for the sign that opens the keyboard.
    let sentence: String?

    var id: String { title }

    static let usual = [
        QuickRequest(glyph: .clock, title: "Saat kaç", sentence: "saat kaç"),
        QuickRequest(glyph: .alarm, title: "Alarm kur", sentence: "Alarm kur"),
        QuickRequest(glyph: .weather, title: "Hava nasıl", sentence: "Hava nasıl"),
        QuickRequest(glyph: .keyboard, title: "Yaz", sentence: nil),
    ]
}

extension HomeParts {
    /// One of the four signs as a button, large enough for a thumb, with a name for VoiceOver. The look draws the key around it.
    func quickKey(_ key: QuickRequest) -> some View {
        Button {
            if let sentence = key.sentence { actions.ask(sentence) } else { writing.request() }
        } label: {
            Label { Text(key.title) } icon: { Sign(key.glyph) }
                .labelStyle(.iconOnly)
                .typeset(\.heading)
                .foregroundStyle(.ink)
                .frame(minWidth: 52, minHeight: 52)
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(key.title)
        .accessibilityHint(key.sentence == nil ? "Yazı alanını açar" : "Sorar")
    }
}
