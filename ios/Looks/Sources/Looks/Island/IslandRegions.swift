import SwiftUI

// The Dynamic Island and the card on the lock screen, without what their buttons do: that only the app and its widgets
// know. Apple leaves 160 points of height for either. In the island iOS cuts off whatever comes closer than 14 points to its
// edge or stands in its round corners, and a question begins 41 points below the top. With 16 below, that leaves 103 (measured
// on pictures of an iPhone 17 Pro Max, 2026-12-25).

/// The upper left of the expanded island. A question needs the room, so the badge steps back.
public struct IslandLeading: View {
    private let state: IslandState

    public init(state: IslandState) { self.state = state }

    public var body: some View {
        let isAsking = state.phase == .asking
        IslandBadge(state: state, size: isAsking ? 20 : 46).padding(isAsking ? EdgeInsets(top: 4, leading: 12, bottom: -4, trailing: 0) : EdgeInsets(top: 12, leading: 4, bottom: 0, trailing: 0))
    }
}

/// The upper right of the expanded island: what stops it, while something can be stopped. As low as the badge, so that both
/// stand next to the text and clear of the corners.
public struct IslandTrailing<Stop: View>: View {
    private let state: IslandState
    private let stop: Stop

    public init(state: IslandState, @ViewBuilder stop: () -> Stop) {
        self.state = state
        self.stop = stop()
    }

    public var body: some View {
        if state.phase == .listening || state.phase == .working { stop.padding(EdgeInsets(top: 12, leading: 0, bottom: 0, trailing: 4)) }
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
            VStack(alignment: .leading, spacing: 8) {
                IslandQuestion(inquiry: inquiry).padding(.horizontal, 2)
                answers
            }
            .padding(.horizontal, 10)
        }
    }
}
