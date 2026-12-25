import SwiftUI

/// Which icon is on the home screen, and how to change it.
public struct IconChoice {
    let current: Look.ID
    let change: (Look) -> Void

    public init(current: Look.ID, change: @escaping (Look) -> Void) {
        self.current = current
        self.change = change
    }
}

public extension Look {
    /// What the icon of this look is called in the app. Nil stands for the one the app comes with.
    var iconName: String? { self == .altimeter ? nil : "Icon-\(id.rawValue)" }

    /// A picture of it, because iOS does not hand out the icon itself.
    internal var iconPicture: Image { Image(decorative: "icon.\(id.rawValue)", bundle: .module) }
}

/// Changes only the icon. Choosing a look changes it along, and iOS answers each time with an alert that no app can avoid.
struct IconButton: View {
    let look: Look
    let choice: IconChoice

    var body: some View {
        let isInUse = choice.current == look.id
        Button { choice.change(look) } label: {
            HStack(spacing: 10) {
                look.iconPicture.resizable().scaledToFit().frame(width: 40, height: 40)
                Text(isInUse ? "Seçili simge" : "Yalnız simgesini al").typeset(\.detail).multilineTextAlignment(.leading)
                Spacer(minLength: 0)
                if isInUse { Sign(.check).typeset(\.detail).foregroundStyle(.signalText) }
            }
            .padding(.leading, 6)
            .padding(.trailing, 12)
            .padding(.vertical, 6)
            .frame(maxWidth: .infinity, minHeight: 52)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .modifier(OnPage())
        .allowsHitTesting(!isInUse)
        .accessibilityLabel("Uygulama simgesi: \(look.name)")
        .accessibilityAddTraits(isInUse ? .isSelected : [])
    }
}

/// A plain card in the corners of the look that is worn. Glass has nothing to show on a page of one colour.
struct OnPage: ViewModifier {
    @Environment(\.look) private var worn

    func body(content: Content) -> some View { content.background(.card, in: worn.corners[\.button]) }
}
