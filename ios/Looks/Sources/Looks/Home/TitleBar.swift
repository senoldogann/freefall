import SwiftUI

/// The bar of iOS with "Freefall" and the settings, or nothing if the look draws them itself.
struct TitledBySystem: ViewModifier {
    let isTitled: Bool
    let openSettings: () -> Void
    @Environment(\.isPicture) private var isPicture
    @Environment(\.colors) private var colors

    #if os(iOS)
    func body(content: Content) -> some View {
        if isPicture {
            content.modifier(DrawnTitleBar(isTitled: isTitled, openSettings: openSettings))
        } else {
            NavigationStack {
                content
                    .toolbar {
                        if isTitled {
                            ToolbarItem(placement: .topBarLeading) { Wordmark() }.sharedBackgroundVisibility(.hidden)
                            ToolbarItem(placement: .topBarTrailing) { Button(action: openSettings) { SettingsLabel() }.tint(colors.ink) }
                        }
                    }
                    .toolbarTitleDisplayMode(.inline)
                    .toolbarVisibility(isTitled ? .automatic : .hidden, for: .navigationBar)
            }
        }
    }
    #else
    func body(content: Content) -> some View { content.modifier(DrawnTitleBar(isTitled: isTitled, openSettings: openSettings)) }
    #endif
}

/// Shows where the bar of iOS would be, in pictures and on the Mac, which has none.
private struct DrawnTitleBar: ViewModifier {
    let isTitled: Bool
    let openSettings: () -> Void

    func body(content: Content) -> some View {
        content.safeAreaInset(edge: .top, spacing: 0) {
            if isTitled {
                HStack {
                    Wordmark().placed(.wordmark)
                    Spacer(minLength: 0)
                    SettingsButton(open: openSettings).placed(.settings)
                }
                .dynamicTypeSize(.large)
                .padding(.horizontal, 16)
                .frame(height: 54)
            }
        }
    }
}

struct Wordmark: View {
    var body: some View { Text(verbatim: "Freefall").typeset(\.wordmark).fixedSize() }
}

/// A round button of its own, for looks that place it themselves. As in a bar of iOS it does not grow with the text.
struct SettingsButton: View {
    let open: () -> Void

    var body: some View {
        Button(action: open) {
            SettingsLabel()
                .labelStyle(.iconOnly)
                .typeset(\.place)
                .dynamicTypeSize(.large)
                .frame(width: 44, height: 44)
                .contentShape(.circle)
                .surface(.control, in: .circle)
        }
        .buttonStyle(.plain)
    }
}

private struct SettingsLabel: View {
    var body: some View { Label { Text("Ayarlar") } icon: { Sign(.gear) } }
}
