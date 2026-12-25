import Looks
import SwiftUI

/// A page of the settings, on the ground and the cards of the look that is worn.
struct Page<Sections: View>: View {
    @ViewBuilder let sections: Sections

    var body: some View {
        Form { Group { sections }.listRowBackground(Rectangle().fill(.card)) }
            .scrollContentBackground(.hidden)
            .background { Rectangle().fill(.page).ignoresSafeArea() }
            .toolbarTitleDisplayMode(.inline)
    }
}

struct Header: View {
    let text: LocalizedStringKey
    init(_ text: LocalizedStringKey) { self.text = text }
    var body: some View { Text(text).typeset(\.label).foregroundStyle(.soft) }
}

struct Footer: View {
    let text: LocalizedStringKey
    init(_ text: LocalizedStringKey) { self.text = text }
    var body: some View { Text(text).typeset(\.detail).foregroundStyle(.soft) }
}

/// Something to do on a page. It has the colour of what can be tapped, because a row by itself does not look it.
struct PageButton: View {
    let text: LocalizedStringKey
    let role: ButtonRole?
    let action: () -> Void

    init(_ text: LocalizedStringKey, role: ButtonRole? = nil, action: @escaping () -> Void) {
        self.text = text
        self.role = role
        self.action = action
    }

    var body: some View { Button(role: role, action: action) { Text(text).foregroundStyle(.signalText) } }
}
