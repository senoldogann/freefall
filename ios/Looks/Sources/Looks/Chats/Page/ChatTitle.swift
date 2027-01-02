import SwiftUI

/// The way back, what the chat is called and is at, and the picture of its steps.
struct ChatTitle: View {
    let title: String
    let standing: ChatStanding
    /// So many helpers are at work.
    let helping: Int
    let hasPicture: Bool
    let actions: ChatActions

    var body: some View {
        HStack(spacing: 12) {
            CornerButton(label: Label { Text(localized("Geri")) } icon: { Sign(.back) }, name: localized("Geri"), open: actions.back)
            if standing == .new {
                Text(title).typeset(\.heading).lineLimit(1).accessibilityAddTraits(.isHeader)
                Spacer(minLength: 0)
            } else {
                menu.frame(maxWidth: .infinity, alignment: .leading)
                if hasPicture { CornerButton(label: Label { Text(localized("Adımlar")) } icon: { Sign(.route) }, name: localized("Adımlar"), open: actions.openSteps) }
            }
        }
        // a bar does not grow with the text, as in iOS
        .dynamicTypeSize(...DynamicTypeSize.xxLarge)
        .padding(.horizontal, 20)
        .padding(.top, 4)
        .padding(.bottom, 8)
    }

    /// The name is the key as well: the small sign beside it only says so.
    private var menu: some View {
        Menu {
            Button { actions.manage(.rename) } label: { Label { Text(localized("Adını değiştir")) } icon: { Sign(.pencil) } }
            Button { actions.manage(.move) } label: { Label { Text(localized("Gruba taşı")) } icon: { Sign(.list) } }
            Button(role: .destructive) { actions.manage(.delete) } label: { Label { Text(localized("Sil")) } icon: { Sign(.trash) } }
        } label: {
            VStack(alignment: .leading, spacing: 1) {
                HStack(spacing: 7) {
                    Text(title).typeset(\.heading).lineLimit(1)
                    Sign(.unfold).font(.system(size: 9, weight: .bold)).foregroundStyle(.soft).frame(width: 18, height: 18).background(.quiet, in: .circle)
                }
                if let (glyph, words) = said {
                    HStack(spacing: 5) {
                        Sign(glyph)
                        Text(words).lineLimit(1)
                        if let since = standing.since {
                            Text(verbatim: "·")
                            SecondsSince(start: since).monospacedDigit().lineLimit(1).fixedSize()
                        }
                    }
                    .typeset(Cut(.sanFrancisco, .caption, .regular))
                    .foregroundStyle(tint)
                }
            }
            .contentShape(.rect)
        }
        .menuStyle(.button)
        .menuIndicator(.hidden)
        .buttonStyle(.plain)
        .accessibilityElement(children: .combine)
        .accessibilityHint(localized("Sohbetle neler yapılabileceğini açar"))
    }

    private var tint: Ink {
        switch standing {
        case .asking: .warning
        case .new, .usingPhone, .working, .waitingForPhone, .done, .failed: .soft
        }
    }

    private var said: (Glyph, String)? {
        switch standing {
        case .new: nil
        case .usingPhone: (.phone, localized("Telefonu kullanıyor"))
        case .working where helping > 0: (.globe, localized("\(helping) yardımcı çalışıyor"))
        case let .working(doing, _): (doing.glyph, doing.goingOn)
        case .waitingForPhone: (.clock, localized("Telefon için sırada"))
        case .asking: (.question, localized("Seni bekliyor"))
        case .done: (.check, localized("Bitti"))
        case .failed: (.warning, localized("Olmadı"))
        }
    }
}

private extension Doing {
    var goingOn: String {
        switch self {
        case .thinking: localized("Düşünüyor")
        case .searching: localized("İnternette arıyor")
        case .opening: localized("Açıyor")
        case .pressing: localized("Dokunuyor")
        case .writing: localized("Yazıyor")
        case .reading: localized("Okuyor")
        case .waiting: localized("Bekliyor")
        case .planning: localized("Planlıyor")
        case .phone: localized("Telefonu kullanıyor")
        }
    }
}

/// A round button in a bar. As in a bar of iOS it does not grow with the text.
struct CornerButton<Title: View>: View {
    let label: Title
    /// For VoiceOver: a sign alone says nothing, not even with a title that is hidden.
    let name: String
    let open: () -> Void

    var body: some View {
        Button(action: open) {
            label
                .labelStyle(.iconOnly)
                .typeset(\.place)
                .dynamicTypeSize(.large)
                .frame(width: 44, height: 44)
                .contentShape(.circle)
                .surface(.control, in: .circle)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(name)
    }
}
