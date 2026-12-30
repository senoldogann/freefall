import SwiftUI

/// The main screen in the look that is worn.
public struct HomeScreen: View {
    private let state: HomeState
    private let markdown: Markdown?
    private let level: @MainActor () -> Double
    private let actions: HomeActions
    @State private var parsed = ParsedAnswer()
    @State private var isUnfolded: Bool
    @Environment(\.look) private var look
    @Environment(\.accessibilityReduceMotion) private var isStill

    /// `level` is how loud the owner speaks right now, 0...1. It is asked in every frame while listening.
    public init(state: HomeState, markdown: Markdown? = nil, level: @escaping @MainActor () -> Double, actions: HomeActions) { self.init(state: state, markdown: markdown, level: level, actions: actions, isUnfolded: false) }

    /// For a picture of an answer that somebody has unfolded.
    public init(unfolded state: HomeState) { self.init(state: state, markdown: nil, level: { 0 }, actions: .none, isUnfolded: true) }

    private init(state: HomeState, markdown: Markdown?, level: @escaping @MainActor () -> Double, actions: HomeActions, isUnfolded: Bool) {
        self.state = state
        self.markdown = markdown
        self.level = level
        self.actions = actions
        self.isUnfolded = isUnfolded
    }

    public var body: some View {
        let answer = answer
        let parts = HomeParts(
            state: state, level: level, actions: actions, answer: answer, isUnfolded: isUnfolded && answer?.unfolded != nil, unfold: { isUnfolded = $0 }
        )
        look.drawing.anyHome(parts)
            .animation(look.motion.flow, value: parts.flight.phase)
            .animation(look.motion.flow, value: isUnfolded)
            .animation(look.motion.flow, value: parts.state.notices)
            .animation(look.motion.flow, value: parts.state.needsPermission)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background {
                look.drawing.anyBackdrop(parts.flight.with { $0.isStill = isStill })
                    .ignoresSafeArea()
                    .accessibilityHidden(true)
            }
            .modifier(TitledBySystem(isTitled: look.titleBar == .system, openHistory: parts.actions.openHistory, openSettings: parts.actions.openSettings))
            // the next answer comes folded again, unless it was written to be read
            .onChange(of: state.flight.phase) { isUnfolded = self.answer?.isWritten == true }
            .onChange(of: state.flight.status) { isUnfolded = self.answer?.isWritten == true }
    }

    private var answer: Answer? {
        switch state.flight.phase {
        case .landed, .failed: parsed.answer(state.flight.status, to: state.flight.heard, parsed: markdown)
        case .idle, .listening, .working, .asking: nil
        }
    }
}

/// Takes an answer apart once, and not again whenever something else on the page changes (0.8 ms for a short one, 7.6 ms for 2,000 letters,
/// measured on the Mac on 2026-12-26).
@MainActor
private final class ParsedAnswer {
    private var last: (text: String, question: String, answer: Answer)?

    func answer(_ text: String, to question: String, parsed: Markdown?) -> Answer {
        if let last, last.text == text, last.question == question { return last.answer }
        let answer = Answer(text, to: question, parsed: parsed)
        last = (text, question, answer)
        return answer
    }
}
