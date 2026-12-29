import SwiftUI

/// The bar of iOS with "Freefall" and the settings, or nothing if the look draws them itself.
struct TitledBySystem: ViewModifier {
    let isTitled: Bool
    let openHistory: () -> Void
    let openSettings: () -> Void
    @Environment(\.isPicture) private var isPicture
    @Environment(\.colors) private var colors

    #if os(iOS)
    func body(content: Content) -> some View {
        if isPicture {
            content.modifier(DrawnTitleBar(isTitled: isTitled, openHistory: openHistory, openSettings: openSettings))
        } else {
            NavigationStack {
                content
                    .toolbar {
                        if isTitled {
                            ToolbarItem(placement: .topBarLeading) { Wordmark() }.sharedBackgroundVisibility(.hidden)
                            ToolbarItemGroup(placement: .topBarTrailing) {
                                Button(action: openHistory) { HistoryLabel() }.tint(colors.ink).accessibilityLabel(HistoryLabel.name)
                                Button(action: openSettings) { SettingsLabel() }.tint(colors.ink).accessibilityLabel(SettingsLabel.name)
                            }
                        }
                    }
                    .toolbarTitleDisplayMode(.inline)
                    .toolbarVisibility(isTitled ? .automatic : .hidden, for: .navigationBar)
            }
        }
    }
    #else
    func body(content: Content) -> some View { content.modifier(DrawnTitleBar(isTitled: isTitled, openHistory: openHistory, openSettings: openSettings)) }
    #endif
}

/// Shows where the bar of iOS would be, in pictures and on the Mac, which has none.
private struct DrawnTitleBar: ViewModifier {
    let isTitled: Bool
    let openHistory: () -> Void
    let openSettings: () -> Void

    func body(content: Content) -> some View {
        content.safeAreaInset(edge: .top, spacing: 0) {
            if isTitled {
                HStack(spacing: 10) {
                    Wordmark().placed(.wordmark)
                    Spacer(minLength: 0)
                    CornerButton(label: HistoryLabel(), name: HistoryLabel.name, open: openHistory).placed(.history)
                    CornerButton(label: SettingsLabel(), name: SettingsLabel.name, open: openSettings).placed(.settings)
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

struct HistoryLabel: View {
    static var name: String { localized("Geçmiş") }

    var body: some View { Label { Text(Self.name) } icon: { Sign(.history) } }
}

struct SettingsLabel: View {
    static var name: String { localized("Ayarlar") }

    var body: some View { Label { Text(Self.name) } icon: { Sign(.gear) } }
}
