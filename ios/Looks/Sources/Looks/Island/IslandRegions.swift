import SwiftUI

// The Dynamic Island and the card on the lock screen, without what their buttons do: that only the app and its widgets
// know. Apple leaves 160 points of height for either.

/// The upper left of the expanded island. A question needs the room, so the badge steps back.
public struct IslandLeading: View {
    private let state: IslandState

    public init(state: IslandState) { self.state = state }

    public var body: some View {
        let isAsking = state.phase == .asking
        IslandBadge(state: state, size: isAsking ? 24 : 46).padding(isAsking ? [.leading, .top] : .leading, isAsking ? 6 : 2)
    }
}

/// The middle of the expanded island. A question is read below instead, where it can be read to the end.
public struct IslandCenter: View {
    private let state: IslandState

    public init(state: IslandState) { self.state = state }

    public var body: some View {
        if state.phase != .asking { IslandReport(state: state).frame(maxWidth: .infinity, minHeight: 46, alignment: .leading) }
    }
}

/// The lower half of the expanded island, while something is asked.
public struct IslandBottom<Answers: View>: View {
    private let state: IslandState
    private let answers: Answers

    public init(state: IslandState, @ViewBuilder answers: () -> Answers) {
        self.state = state
        self.answers = answers()
    }

    public var body: some View {
        if let inquiry = state.inquiry {
            VStack(alignment: .leading, spacing: 9) {
                IslandQuestion(inquiry: inquiry)
                answers
            }
            .padding(.horizontal, 2)
        }
    }
}
