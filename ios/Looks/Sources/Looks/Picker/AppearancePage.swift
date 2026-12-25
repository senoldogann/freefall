import SwiftUI

/// The page "Görünüm": how Freefall looks, which letters it uses and how large they are. Everything applies at once.
public struct AppearancePage: View {
    @Binding private var taste: Taste
    private let icon: IconChoice?
    @Environment(\.dynamicTypeSize) private var textSize

    public init(taste: Binding<Taste>, icon: IconChoice?) {
        _taste = taste
        self.icon = icon
    }

    public var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 32) {
                gallery("Klasikler", Look.classics)
                gallery("2027 Malzeme", Look.materials)
                gallery("2027 İkon", Look.icons)
                Letters(taste: $taste)
            }
            .padding(20)
        }
        .background { Rectangle().fill(.page).ignoresSafeArea() }
    }

    private func gallery(_ title: String, _ looks: [Look]) -> some View {
        VStack(alignment: .leading, spacing: 16) {
            Text(title).typeset(\.heading).accessibilityAddTraits(.isHeader)
            LazyVGrid(columns: columns, alignment: .leading, spacing: 24) {
                ForEach(looks) { look in
                    LookCard(look: look, family: taste.family, isChosen: look.id == taste.look, icon: icon) { taste.look = look.id }
                }
            }
        }
    }

    /// Very large text needs the whole width, or its words break.
    private var columns: [GridItem] {
        Array(repeating: GridItem(.flexible(), spacing: 16, alignment: .topLeading), count: textSize.isAccessibilitySize ? 1 : 2)
    }
}

/// Family and size, with two sentences that have every letter which many fonts lack.
private struct Letters: View {
    @Binding var taste: Taste
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        let columns = [GridItem(.adaptive(minimum: textSize.isAccessibilitySize ? 400 : 118), spacing: 10)]
        VStack(alignment: .leading, spacing: 14) {
            Text("Yazı tipi").typeset(\.heading).accessibilityAddTraits(.isHeader)
            VStack(alignment: .leading, spacing: 6) {
                Text("Işığı söndür, çağrıyı aç.").typeset(\.sentence)
                Text("Öğleden sonra 14.30'da İzmir'de yağmur var, şemsiyeni unutma.").foregroundStyle(.soft)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(16)
            .modifier(OnPage())
            LazyVGrid(columns: columns, spacing: 10) {
                FamilyTile(family: nil, isChosen: taste.family == nil) { taste.family = nil }
                ForEach(Family.allCases) { family in
                    FamilyTile(family: family, isChosen: taste.family == family) { taste.family = family }
                }
            }
            Text("Yazı boyutu").typeset(\.heading).padding(.top, 14).accessibilityAddTraits(.isHeader)
            LazyVGrid(columns: columns, spacing: 10) {
                ForEach(TextSize.allCases) { size in
                    SizeTile(size: size, isChosen: taste.size == size) { taste.size = size }
                }
            }
        }
    }
}
