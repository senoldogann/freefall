import SwiftUI

/// The words or the question, and below them the steps of a longer job. What is asked has to be read to the end, so the steps
/// never stand above it.
struct AboveSteps<Content: View>: View {
    let steps: [JobStep]
    let isShown: Bool
    @ViewBuilder let content: Content

    var body: some View {
        if isShown {
            VStack(spacing: 24) {
                content
                Steps(steps: steps)
            }
            .entering(\.wording)
        }
    }
}

/// How far each step is.
private struct Steps: View {
    let steps: [JobStep]
    @Environment(\.look) private var look
    @ScaledMetric private var sign: CGFloat = 24

    var body: some View {
        if !steps.isEmpty {
            VStack(alignment: .leading, spacing: 12) {
                ForEach(Array(steps.enumerated()), id: \.offset) { _, step in
                    Label { Text(step.title).fixedSize(horizontal: false, vertical: true) } icon: { Sign(step.state.glyph).foregroundStyle(step.state.isCalling ? .signalText : .soft).frame(width: sign) }
                        .labelStyle(.titleAndIcon)
                        .typeset(step.state == .running ? \.heading : \.body)
                        .foregroundStyle(step.state == .waiting || step.state == .skipped ? .soft : .ink)
                        .accessibilityElement(children: .combine)
                        .accessibilityValue(Text(step.state.title))
                }
            }
            .multilineTextAlignment(.leading)
            .frame(maxWidth: .infinity, alignment: .leading)
            .placed(.steps)
            .animation(look.motion.quick, value: steps)
        }
    }
}

private extension JobStep.State {
    var glyph: Glyph {
        switch self {
        case .waiting: .clock
        case .running: .down
        case .done: .check
        case .parked: .hand
        case .failed: .close
        case .unsure: .question
        case .skipped: .minus
        }
    }

    var title: LocalizedStringResource {
        switch self {
        case .waiting: "Sırada"
        case .running: "Yapılıyor"
        case .done: "Tamam"
        case .parked: "Seni bekliyor"
        case .failed: "Olmadı"
        case .unsure: "Emin değilim"
        case .skipped: "Yapılmadı"
        }
    }

    /// Something to look at.
    var isCalling: Bool { self == .running || self == .parked || self == .failed || self == .unsure }
}
