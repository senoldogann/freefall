import SwiftUI

/// What is asked, whom it concerns and, on its own, the very text that would go out.
struct QuestionCard: View {
    let inquiry: Inquiry?
    @Environment(\.look) private var look
    @Environment(\.multilineTextAlignment) private var alignment

    var body: some View {
        if let inquiry {
            VStack(alignment: alignment.asHorizontal, spacing: 14) {
                VStack(alignment: alignment.asHorizontal, spacing: 4) {
                    Text(inquiry.question).typeset(\.question)
                    Text(inquiry.place).typeset(\.place).foregroundStyle(.soft)
                }
                if !inquiry.content.isEmpty {
                    Text(inquiry.content)
                        .multilineTextAlignment(.leading)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(16)
                        .surface(.card, in: look.corners[\.control])
                }
            }
            .frame(maxWidth: .infinity, alignment: Alignment(horizontal: alignment.asHorizontal, vertical: .top))
            .accessibilityElement(children: .combine)
            .placed(.question)
            .entering(\.wording)
        }
    }
}
