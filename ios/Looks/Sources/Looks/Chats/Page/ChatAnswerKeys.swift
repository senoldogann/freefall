import SwiftUI

/// What the page has to know of the answer that came last, besides its words.
public struct LastAnswer: Equatable, Sendable {
    /// Whether it is being said right now.
    public let isRead: Bool
    /// Whether it names places that can be shown on the map.
    public let hasPlaces: Bool

    public init(isRead: Bool, hasPlaces: Bool) {
        self.isRead = isRead
        self.hasPlaces = hasPlaces
    }

    public static let plain = LastAnswer(isRead: false, hasPlaces: false)
}

/// What can be done with the answer that came last: quiet signs right below it.
struct ChatAnswerKeys: View {
    let text: String
    let last: LastAnswer
    let actions: ChatActions
    @State private var isCopied = false
    @Environment(\.chatScale) private var scale

    var body: some View {
        HStack(spacing: 2) {
            key(isCopied ? .check : .copy, isCopied ? localized("Kopyalandı") : localized("Kopyala")) {
                actions.copy(Markdown.plain(text))
                isCopied = true
            }
            if last.isRead { key(.stop, localized("Sustur"), action: actions.hush) } else { key(.voice, localized("Sesli oku")) { actions.readAloud(text) } }
            if last.hasPlaces { key(.place, localized("Harita"), action: actions.showOnMap) }
        }
        .foregroundStyle(.soft)
        // the sign stands below the first letter, and the room for a finger around it
        .padding(.leading, ChatSpace.margin - (side - sign) / 2)
        .task(id: isCopied) {
            guard isCopied, (try? await Task.sleep(for: .seconds(2))) != nil else { return }
            isCopied = false
        }
    }

    private var sign: CGFloat { 16 * min(max(scale, 1), 1.5) }
    private var side: CGFloat { max(40, sign * 2) }

    private func key(_ glyph: Glyph, _ name: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Sign(glyph).font(.system(size: sign)).contentTransition(.symbolEffect(.replace)).frame(width: side, height: side).contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(name)
    }
}
