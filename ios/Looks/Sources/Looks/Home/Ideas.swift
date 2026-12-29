import SwiftUI

/// What one could ask, for whoever has not asked anything yet.
struct Ideas: View {
    let style: IdeaStyle
    let ask: (String) -> Void

    private static var sentences: [String] { [localized("Karanlık modu aç"), localized("Yarın sabah 7'ye alarm kur"), localized("Her sabah 8'de hava durumunu söyle")] }

    var body: some View {
        VStack(alignment: .leading, spacing: style == .lines ? 4 : 10) {
            Text(localized("Şunları deneyebilirsin")).typeset(\.label).foregroundStyle(.soft)
            switch style {
            case .lines: VStack(alignment: .leading, spacing: 0) { rows }
            case .cards: VStack(alignment: .leading, spacing: 10) { rows }
            case .strip: ScrollView(.horizontal) { HStack(alignment: .top, spacing: 10) { rows } }.scrollIndicators(.hidden).scrollClipDisabled()
            }
        }
        .multilineTextAlignment(.leading)
        .placed(.ideas)
        .entering(\.entrance)
    }

    private var rows: some View { ForEach(Self.sentences, id: \.self) { sentence in IdeaRow(sentence: sentence, style: style) { ask(sentence) } } }
}

private struct IdeaRow: View {
    let sentence: String
    let style: IdeaStyle
    let ask: () -> Void
    @Environment(\.look) private var look
    @Environment(\.dynamicTypeSize) private var textSize
    @Environment(\.pixelLength) private var hair

    var body: some View {
        let button = Button(action: ask) {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                Text(sentence)
                Spacer(minLength: 0)
                Sign(.open).typeset(\.detail).foregroundStyle(.soft)
            }
            .padding(style == .lines ? EdgeInsets(top: 12, leading: 0, bottom: 12, trailing: 0) : EdgeInsets(top: 14, leading: 16, bottom: 14, trailing: 16))
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityHint(localized("Yapar"))
        switch style {
        case .lines: button.overlay(alignment: .bottom) { Rectangle().fill(.line).frame(height: hair) }
        case .cards: button.surface(.control, in: look.corners[\.button])
        case .strip: button.frame(width: textSize.isAccessibilitySize ? 340 : 230).surface(.control, in: look.corners[\.button])
        }
    }
}
