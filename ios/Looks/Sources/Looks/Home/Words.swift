import SwiftUI

/// What is going on and what was said or came of it.
struct Words: View {
    let flight: Flight
    @Environment(\.multilineTextAlignment) private var alignment

    var body: some View {
        if flight.inquiry == nil {
            VStack(alignment: alignment.asHorizontal, spacing: 8) {
                switch flight.phase {
                case .idle:
                    Text("Dokun ve söyle").typeset(\.sentence)
                    Text(flight.status.isEmpty ? "Ya da telefonun arkasına iki kez vur" : flight.status).foregroundStyle(.soft)
                case .listening:
                    Text("Dinliyorum").typeset(\.state).foregroundStyle(.signalText)
                    Text(flight.heard.isEmpty ? "…" : flight.heard).typeset(\.sentence)
                case .working, .asking:
                    Text(flight.status == flight.heard ? "Başlıyorum" : flight.status).typeset(\.state).foregroundStyle(.signalText)
                    Text(flight.heard).typeset(\.sentence)
                case .landed, .failed:
                    Text(flight.status).typeset(\.sentence)
                    Text(flight.heard).foregroundStyle(.soft)
                }
            }
            .frame(maxWidth: .infinity, minHeight: 76, alignment: Alignment(horizontal: alignment.asHorizontal, vertical: .top))
            .contentTransition(.opacity)
            .accessibilityElement(children: .combine)
            .placed(.words)
            .entering(\.wording)
        }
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
