import SwiftUI

/// The phase, and below it what was heard, is being done or came out.
public struct IslandReport: View {
    private let state: IslandState

    public init(state: IslandState) { self.state = state }

    public var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            if state.isCovered {
                HStack(spacing: 5) {
                    Sign(.vault)
                    Text("Claude görmüyor")
                }
                .typeset(\.detail)
                .foregroundStyle(.signalText)
            } else {
                Text(state.phase.title).typeset(\.detail).foregroundStyle(.soft)
            }
            Text(state.text.isEmpty ? "Söyle, yapayım" : state.text)
                .typeset(\.heading)
                .lineLimit(3)
                .contentTransition(.opacity)
        }
        .accessibilityElement(children: .combine)
    }
}

/// What is asked, whom it concerns, and the text that would go out.
public struct IslandQuestion: View {
    private let inquiry: Inquiry
    @Environment(\.lettering) private var lettering

    public init(inquiry: Inquiry) { self.inquiry = inquiry }

    public var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text("\(inquiry.question) \(Text(inquiry.place).font(lettering.font(\.body)).foregroundStyle(.soft))")
                .lineHeight(.multiple(factor: 1.2))
                .typeset(\.heading)
                .lineLimit(1)
            Text(inquiry.content)
                .lineHeight(.multiple(factor: 1.2))
                .typeset(\.detail)
                .lineLimit(2)
                .fixedSize(horizontal: false, vertical: true)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
    }
}
