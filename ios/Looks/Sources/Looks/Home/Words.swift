import SwiftUI

/// What is going on and what was said or came of it.
struct Words: View {
    let flight: Flight
    /// What came of it, once something did.
    let answer: Answer?
    let isUnfolded: Bool
    let unfold: () -> Void
    @Environment(\.multilineTextAlignment) private var alignment

    var body: some View {
        // what is long begins where it will go on once it is unfolded
        let alignment = answer?.unfolded == nil ? alignment : .leading
        if flight.inquiry == nil {
            Group {
                if let answer { Said(answer: answer, question: flight.heard, isUnfolded: isUnfolded, unfold: unfold) } else { news }
            }
            .frame(maxWidth: .infinity, minHeight: 76, alignment: Alignment(horizontal: alignment.asHorizontal, vertical: .top))
            .multilineTextAlignment(alignment)
            .contentTransition(.opacity)
            .placed(.words)
            .entering(\.wording)
        }
    }

    private var news: some View {
        VStack(alignment: alignment.asHorizontal, spacing: 8) {
            switch flight.phase {
            case .idle, .landed, .failed:
                Text(localized("Dokun ve söyle")).typeset(\.sentence)
                Text(flight.status.isEmpty ? localized("Ya da telefonun arkasına iki kez vur") : flight.status).typeset(\.body).foregroundStyle(.soft)
            case .listening:
                Text(localized("Dinliyorum")).typeset(\.state).foregroundStyle(.signalText)
                Text(flight.heard.isEmpty ? "…" : flight.heard).typeset(\.sentence)
            case .working, .asking:
                Text(flight.status == flight.heard ? localized("Başlıyorum") : flight.status).typeset(\.state).foregroundStyle(.signalText)
                Text(flight.heard).typeset(\.sentence)
            }
        }
        .accessibilityElement(children: .combine)
    }
}

extension TextAlignment {
    var asHorizontal: HorizontalAlignment {
        switch self {
        case .leading: .leading
        case .center: .center
        case .trailing: .trailing
        }
    }
}
