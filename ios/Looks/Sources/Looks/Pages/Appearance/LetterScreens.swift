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

/// The page "Yazı boyutu". Every name is as large as it makes the text, and a choice holds at once.
public struct SizeScreen: View {
    private let size: TextSize
    private let choose: (TextSize) -> Void
    @Environment(\.dynamicTypeSize) private var worn

    public init(size: TextSize, choose: @escaping (TextSize) -> Void) {
        self.size = size
        self.choose = choose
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
        }
    }
}

/// Two sentences with every letter that many fonts lack.
private struct Example: View {
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            PageText(localized("Işığı söndür, çağrıyı aç."), \.sentence)
            PageText(localized("Öğleden sonra 14.30'da İzmir'de yağmur var, şemsiyeni unutma."), \.body).foregroundStyle(.soft)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(PageMetrics.inset)
        .accessibilityElement(children: .combine)
        .accessibilityLabel(localized("Örnek yazı"))
    }
}
