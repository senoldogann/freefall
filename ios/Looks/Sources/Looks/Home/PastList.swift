import SwiftUI

/// What was asked before. While there is nothing yet, what one could ask.
struct PastList: View {
    let requests: [PastRequest]
    let isShown: Bool
    let style: PastStyle
    let ask: (String) -> Void

    private static let ideas = ["Karanlık modu aç", "Yarın sabah 7'ye alarm kur", "Her sabah 8'de hava durumunu söyle"]

    var body: some View {
        if isShown {
            if style == .history, requests.isEmpty {
                Color.clear.frame(height: 1).placed(.past)
            } else {
                VStack(alignment: .leading, spacing: style == .lines ? 4 : 10) {
                    Text(requests.isEmpty ? "Şunları deneyebilirsin" : "Son yapılanlar").typeset(\.label).foregroundStyle(.soft)
                    switch style {
                    case .lines: VStack(alignment: .leading, spacing: 0) { rows }
                    case .cards, .history: VStack(alignment: .leading, spacing: 10) { rows }
                    case .strip: ScrollView(.horizontal) { HStack(alignment: .top, spacing: 10) { rows } }.scrollIndicators(.hidden).scrollClipDisabled()
                    }
                }
                .multilineTextAlignment(.leading)
                .placed(.past)
                .entering(\.entrance)
            }
        }
    }

    @ViewBuilder
    private var rows: some View {
        if requests.isEmpty {
            ForEach(Self.ideas, id: \.self) { idea in PastRow(request: idea, result: nil, hasWorked: true, style: style) { ask(idea) } }
        } else {
            ForEach(requests.prefix(style == .strip ? 8 : style == .history ? 2 : 4)) { past in PastRow(request: past.request, result: past.result, hasWorked: past.hasWorked, style: style) { ask(past.request) } }
        }
    }
}

private struct PastRow: View {
    let request: String
    let result: String?
    let hasWorked: Bool
    let style: PastStyle
    let again: () -> Void
    @Environment(\.look) private var look
    @Environment(\.dynamicTypeSize) private var textSize
    @Environment(\.pixelLength) private var hair

    var body: some View {
        let button = Button(action: again) {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                VStack(alignment: .leading, spacing: 3) {
                    Text(request)
                    if let result { Outcome(text: result, hasWorked: hasWorked) }
                }
                Spacer(minLength: 0)
                Sign(result == nil ? .open : .again).typeset(\.detail).foregroundStyle(.soft)
            }
            .padding(style == .lines ? EdgeInsets(top: 12, leading: 0, bottom: 12, trailing: 0) : EdgeInsets(top: 14, leading: 16, bottom: 14, trailing: 16))
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityHint(result == nil ? "Yapar" : "Yeniden yapar")
        switch style {
        case .lines: button.overlay(alignment: .bottom) { Rectangle().fill(.line).frame(height: hair) }
        case .cards, .history: button.surface(.control, in: look.corners[\.button])
        case .strip: button.frame(width: textSize.isAccessibilitySize ? 340 : 230).surface(.control, in: look.corners[\.button])
        }
    }
}

private struct Outcome: View {
    let text: String
    let hasWorked: Bool

    var body: some View {
        Label { Text(text) } icon: { Sign(hasWorked ? .check : .warning) }
            .labelStyle(.titleAndIcon)
            .typeset(\.detail)
            .foregroundStyle(hasWorked ? .soft : .alert)
            .lineLimit(2)
    }
}
