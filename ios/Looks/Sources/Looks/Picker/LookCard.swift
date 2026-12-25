import SwiftUI

/// One look to choose from: what the main screen becomes, what the look is called, and its icon as a choice of its own.
struct LookCard: View {
    let look: Look
    let family: Family?
    let isChosen: Bool
    /// Nil where the icon cannot be changed.
    let icon: IconChoice?
    let choose: () -> Void
    @State private var state = Rehearsal.still

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Button(action: choose) {
                VStack(alignment: .leading, spacing: 10) {
                    HomePicture(look: look, family: family, state: state).modifier(Framed(isChosen: isChosen)).frame(maxWidth: 220)
                    HStack(alignment: .top, spacing: 8) {
                        look.iconPicture.resizable().scaledToFit().frame(width: 28, height: 28).clipShape(RoundedRectangle(cornerRadius: 7, style: .continuous))
                        VStack(alignment: .leading, spacing: 2) {
                            Text(look.name).typeset(\.heading)
                            Text(look.motto).typeset(\.detail).foregroundStyle(.soft).fixedSize(horizontal: false, vertical: true)
                        }
                    }
                }
                .multilineTextAlignment(.leading)
                .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .accessibilityAddTraits(isChosen ? .isSelected : [])
            if let icon { IconButton(look: look, choice: icon) }
        }
        .task(id: isChosen) { await play() }
    }

    private func play() async {
        guard isChosen else { return state = Rehearsal.still }
        for (moment, length) in Rehearsal.moments {
            state = moment
            // stops at once when another look is chosen or the page is left
            guard (try? await Task.sleep(for: length)) != nil else { return }
        }
    }
}

private struct Framed: ViewModifier {
    let isChosen: Bool

    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: 26, style: .continuous)
        content
            .clipShape(shape)
            .overlay { shape.strokeBorder(isChosen ? .signal : .line, lineWidth: isChosen ? 4 : 1) }
            .overlay(alignment: .bottomTrailing) {
                if isChosen {
                    Sign(.check)
                        .typeset(\.heading)
                        .dynamicTypeSize(.large)
                        .foregroundStyle(.onSignal)
                        .frame(width: 34, height: 34)
                        .background(.signal, in: .circle)
                        .padding(12)
                }
            }
    }
}
