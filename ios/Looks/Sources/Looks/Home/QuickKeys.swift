import SwiftUI

/// What an icon-first look asks with one sign, where others show sentences to choose from.
struct QuickRequest: Identifiable {
    let glyph: Glyph
    /// One word for it, under the sign.
    let name: String
    let title: String
    let sentence: String

    var id: String { title }

    static var usual: [QuickRequest] { [
        QuickRequest(glyph: .clock, name: localized("Saat"), title: localized("Saat kaç"), sentence: localized("saat kaç")),
        QuickRequest(glyph: .alarm, name: localized("Alarm"), title: localized("Alarm kur"), sentence: localized("Alarm kur")),
        QuickRequest(glyph: .weather, name: localized("Hava"), title: localized("Hava nasıl"), sentence: localized("Hava nasıl")),
        // the phone knows this one without the Mac
        QuickRequest(glyph: .calendar, name: localized("Takvim"), title: localized("Bugün takvimimde ne var"), sentence: localized("Bugün takvimimde ne var")),
    ] }
}

extension HomeParts {
    /// One of the four signs as a round button with its name in it, as in the bar of an app. The look draws the key around it. A key that is
    /// too small for both keeps the sign.
    func quickKey(_ key: QuickRequest, size: CGFloat) -> some View {
        pressing(key) {
            VStack(spacing: 1) {
                Sign(key.glyph).typeset(size < 58 ? Self.sign : Cut(.sanFrancisco, .title3, .semibold)).frame(height: 24)
                if size >= 58 { Text(key.name).typeset(Cut(.sanFrancisco, .caption2, .semibold)).fixedSize() }
            }
            // the circle is narrower where the name stands
            .offset(y: size < 58 ? 0 : -1)
            .frame(width: size, height: size)
        }
        .dynamicTypeSize(...DynamicTypeSize.xLarge)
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
            actions.ask(key.sentence)
        } label: {
            label().foregroundStyle(.ink).contentShape(.rect)
        }
        .buttonStyle(.plain)
        // four of them stand next to each other, also where letters are at their largest
        .dynamicTypeSize(...DynamicTypeSize.accessibility1)
        .accessibilityLabel(key.title)
        .accessibilityHint(localized("Sorar"))
    }
}
