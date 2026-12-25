import SwiftUI

/// Shown only while it is true: without the Mac there is only what the phone does by itself.
struct ConnectionChip: View {
    let isShown: Bool
    @Environment(\.look) private var look

    var body: some View {
        if isShown {
            Label { Text("Mac'ine bağlı değil") } icon: { Sign(.warning) }
                .typeset(\.label)
                .foregroundStyle(.signalText)
                .padding(.horizontal, 14)
                .padding(.vertical, 8)
                .surface(.card, in: look.corners[\.chip])
                .placed(.connection)
                .entering(\.entrance)
        }
    }
}
