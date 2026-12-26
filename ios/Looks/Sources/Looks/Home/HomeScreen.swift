import SwiftUI

/// The main screen in the look that is worn.
public struct HomeScreen: View {
    private let state: HomeState
    private let level: @MainActor () -> Double
    private let actions: HomeActions
    @State private var writing = WritingFocus()
    @State private var isUnfolded: Bool
    @Environment(\.look) private var look
    @Environment(\.accessibilityReduceMotion) private var isStill

    /// `level` is how loud the owner speaks right now, 0...1. It is asked in every frame while listening.
    public init(state: HomeState, level: @escaping @MainActor () -> Double, actions: HomeActions) { self.init(state: state, level: level, actions: actions, isUnfolded: false) }

    /// For a picture of an answer that somebody has unfolded.
    public init(unfolded state: HomeState) { self.init(state: state, level: { 0 }, actions: .none, isUnfolded: true) }

    private init(state: HomeState, level: @escaping @MainActor () -> Double, actions: HomeActions, isUnfolded: Bool) {
        self.state = state
        self.level = level
        self.actions = actions
        self.isUnfolded = isUnfolded
    }

    public var body: some View {
        let answer = answer
        let parts = HomeParts(
            state: state, level: level, actions: actions, writing: writing, answer: answer, isUnfolded: isUnfolded && answer?.unfolded != nil, unfold: { isUnfolded = $0 }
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
            // the next answer comes folded again
            .onChange(of: state.flight.phase) { isUnfolded = false }
            .onChange(of: state.flight.status) { isUnfolded = false }
    }

    private var answer: Answer? {
        switch state.flight.phase {
        case .landed, .failed: Answer(state.flight.status)
        case .idle, .listening, .working, .asking: nil
        }
    }
}
