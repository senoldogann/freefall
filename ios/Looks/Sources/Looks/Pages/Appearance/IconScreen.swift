import SwiftUI

/// The page "Uygulama simgesi". Every change makes iOS say so, which no app can avoid.
public struct IconScreen: View {
    private let looks: [Look]
    private let icon: IconState
    private let choose: (Look) -> Void
    private let setFollowsLook: (Bool) -> Void
    @Environment(\.dynamicTypeSize) private var textSize

    public init(looks: [Look], icon: IconState, choose: @escaping (Look) -> Void, setFollowsLook: @escaping (Bool) -> Void) {
        self.looks = looks
        self.icon = icon
        self.choose = choose
        self.setFollowsLook = setFollowsLook
    }

    public var body: some View {
        PageScreen(localized("Uygulama simgesi")) {
            PageGroup(nil, note: icon.followsLook ? localized("Aşağıdan bir simge seçersen bu kapanır.") : nil) {
                SwitchRow(RowLabel(localized("Görünümle birlikte değişsin")), isOn: Binding { icon.followsLook } set: { setFollowsLook($0) })
            }
            // very large text needs the whole width, or its words break
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 12, alignment: .top), count: textSize.isAccessibilitySize ? 1 : 3), spacing: 20) {
                ForEach(looks) { look in IconTile(look: look, isUsed: look.id == icon.current) { choose(look) } }
            }
        }
    }
}

private struct IconTile: View {
    let look: Look
    let isUsed: Bool
    let choose: () -> Void
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        let layout = textSize.isAccessibilitySize ? AnyLayout(HStackLayout(spacing: 16)) : AnyLayout(VStackLayout(spacing: 6))
        Button(action: choose) {
            layout {
                look.iconPicture
                    .resizable()
                    .scaledToFit()
                    .frame(width: 72, height: 72)
                    .overlay(alignment: .bottomTrailing) { if isUsed { CheckBadge().offset(x: 8, y: 8) } }
                PageText(look.name, isUsed ? \.label : \.detail)
                    .foregroundStyle(isUsed ? .ink : .soft)
                    .multilineTextAlignment(textSize.isAccessibilitySize ? .leading : .center)
                    .frame(maxWidth: .infinity, alignment: textSize.isAccessibilitySize ? .leading : .center)
            }
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(look.name)
        .accessibilityAddTraits(isUsed ? .isSelected : [])
    }
}
