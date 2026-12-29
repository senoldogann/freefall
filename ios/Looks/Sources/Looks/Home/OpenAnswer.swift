import SwiftUI

/// An answer that somebody may want to hear again or to take along, for the controls below it.
struct OpenAnswer {
    let text: String
    /// Whether it is being said right now.
    let isRead: Bool
    let hasPlaces: Bool
    /// Nil as long as nothing is unfolded.
    let fold: (() -> Void)?
}

/// What can be done with an answer, always in reach of the thumb however long the answer is.
struct AnswerKeys: View {
    let answer: OpenAnswer
    let actions: HomeActions
    @State private var isCopied = false

    var body: some View {
        ViewThatFits(in: .horizontal) {
            keys.labelStyle(.titleAndIcon)
            keys.labelStyle(.iconOnly)
        }
        .typeset(\.label)
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
        .foregroundStyle(.signalText)
        .buttonStyle(.plain)
        .task(id: isCopied) {
            guard isCopied, (try? await Task.sleep(for: .seconds(2))) != nil else { return }
            isCopied = false
        }
    }

    private var keys: some View {
        HStack(spacing: 0) {
            if answer.hasPlaces { key(localized("Harita"), .place, action: actions.showOnMap) }
            key(isCopied ? localized("Kopyalandı") : localized("Kopyala"), isCopied ? .check : .copy) {
                actions.copy(Markdown.plain(answer.text))
                isCopied = true
            }
            if answer.isRead { key(localized("Sustur"), .stop, action: actions.hush) } else { key(localized("Sesli oku"), .voice, action: actions.readAloud) }
            if let fold = answer.fold { key(localized("Gizle"), .fold, action: fold) }
        }
    }

    private func key(_ name: String, _ glyph: Glyph, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Label { Text(name).lineLimit(1).fixedSize() } icon: { Sign(glyph) }
                .padding(.horizontal, 6)
                .frame(maxWidth: .infinity, minHeight: 44)
                .contentShape(.rect)
        }
        .accessibilityLabel(name)
    }
}
