import SwiftUI

/// The name of the book, and the way to the settings.
struct InkHead: View {
    let parts: HomeParts
    let margin: CGFloat

    var body: some View {
        HStack {
            parts.wordmark
            Spacer(minLength: 0)
            // its sign has 12 points of air on each side
            parts.settings.padding(.trailing, -12)
        }
        .dynamicTypeSize(.large)
        .dressed(.bare)
        .padding(.horizontal, margin)
        .frame(height: 48)
    }
}
