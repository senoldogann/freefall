import SwiftUI

/// The page "Yazı tipi". Every name is set in its own letters, and a choice holds at once.
public struct FamilyScreen: View {
    private let taste: Taste
    private let choose: (Family?) -> Void

    public init(taste: Taste, choose: @escaping (Family?) -> Void) {
        self.taste = taste
        self.choose = choose
    }

    public var body: some View {
        PageScreen(localized("Yazı tipi")) {
            PageGroup { Example() }
            PageGroup {
                ChoiceRow(RowLabel(localized("Görünüme göre")).detail(Look.named(taste.look).type.body.family.name), isChosen: taste.family == nil) { choose(nil) }
                    .environment(\.family, nil)
                ForEach(Family.allCases) { family in
                    ChoiceRow(RowLabel(family.name), isChosen: taste.family == family) { choose(family) }.environment(\.family, family)
                }
            }
        }
    }
}

/// The page "Yazı boyutu". Every name is as large as it makes the text, and a choice holds at once. The chats have a size of their own on top of that.
public struct SizeScreen: View {
    private let size: TextSize
    private let chats: Double
    private let choose: (TextSize) -> Void
    private let chooseForChats: (Double) -> Void
    @Environment(\.dynamicTypeSize) private var worn

    public init(size: TextSize, chats: Double, choose: @escaping (TextSize) -> Void, chooseForChats: @escaping (Double) -> Void) {
        self.size = size
        self.chats = chats
        self.choose = choose
        self.chooseForChats = chooseForChats
    }

    public var body: some View {
        PageScreen(localized("Yazı boyutu")) {
            PageGroup { Example() }
            PageGroup {
                ForEach(TextSize.allCases) { one in
                    ChoiceRow(RowLabel(one.name).detail(one == .system ? localized("Telefonun yazı boyutunu izler") : nil), isChosen: one == size) { choose(one) }
                        // whoever needs the largest letters could not read the small ones
                        .dynamicTypeSize(worn > .accessibility1 ? worn : one.step ?? worn)
                }
            }
            PageGroup(localized("Sohbetler")) {
                PointsRow(size: chats, choose: chooseForChats)
                Text(Example.sentence).chat(.answer).chatSized().frame(maxWidth: .infinity, alignment: .leading).padding(PageMetrics.inset)
            }
        }
    }
}

/// A size in points, larger or smaller by one with each touch.
private struct PointsRow: View {
    let size: Double
    let choose: (Double) -> Void

    var body: some View {
        RowFrame { RowFace(RowLabel(localized("Yazı")).value(Int(size).formatted())) } end: {
            HStack(spacing: 6) {
                key(.minus, size - 1)
                key(.plus, size + 1)
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(localized("Sohbetlerin yazı boyutu"))
        .accessibilityValue(Int(size).formatted())
        .accessibilityAdjustableAction { direction in
            let next = direction == .increment ? size + 1 : size - 1
            if ChatTextSize.range.contains(next) { choose(next) }
        }
    }

    private func key(_ glyph: Glyph, _ next: Double) -> some View {
        let isPossible = ChatTextSize.range.contains(next)
        return Button { choose(next) } label: {
            Sign(glyph).imageScale(.small).frame(width: 44, height: 34).background(.quiet, in: .capsule).contentShape(.rect.inset(by: -5)).opacity(isPossible ? 1 : 0.35)
        }
        .buttonStyle(.plain)
        .disabled(!isPossible)
    }
}

/// Two sentences with every letter that many fonts lack.
private struct Example: View {
    static var sentence: String { localized("Öğleden sonra 14.30'da İzmir'de yağmur var, şemsiyeni unutma.") }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            PageText(localized("Işığı söndür, çağrıyı aç."), \.sentence)
            PageText(Self.sentence, \.body).foregroundStyle(.soft)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(PageMetrics.inset)
        .accessibilityElement(children: .combine)
        .accessibilityLabel(localized("Örnek yazı"))
    }
}
