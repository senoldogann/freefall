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
