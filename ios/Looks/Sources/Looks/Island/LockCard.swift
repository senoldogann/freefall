import SwiftUI

/// The card of a flight on the lock screen.
public struct LockCard<Stop: View, Answers: View>: View {
    private let state: IslandState
    private let stop: Stop
    private let answers: Answers

    /// `stop` is shown while something can be stopped, `answers` while something is asked.
    public init(state: IslandState, @ViewBuilder stop: () -> Stop, @ViewBuilder answers: () -> Answers) {
        self.state = state
        self.stop = stop()
        self.answers = answers()
    }

    public var body: some View {
        VStack(spacing: 12) {
            HStack(spacing: 14) {
                IslandBadge(state: state, size: 48)
                if let inquiry = state.inquiry { IslandQuestion(inquiry: inquiry) } else { IslandReport(state: state) }
                Spacer(minLength: 0)
                if state.phase == .listening || state.phase == .working { stop }
            }
            if state.inquiry != nil { answers }
        }
        .padding(16)
    }
}

/// The card of a timer on the lock screen.
public struct AlarmCard<Time: View, Buttons: View>: View {
    private let isTimer: Bool
    private let time: Time
    private let buttons: Buttons

    public init(isTimer: Bool, @ViewBuilder time: () -> Time, @ViewBuilder buttons: () -> Buttons) {
        self.isTimer = isTimer
        self.time = time()
        self.buttons = buttons()
    }

    public var body: some View {
        HStack(spacing: 14) {
            AlarmSign(isTimer: isTimer).typeset(\.sentence)
            time.typeset(\.number).monospacedDigit()
            Spacer(minLength: 0)
            HStack(spacing: 8) { buttons }
        }
        .padding(16)
    }
}
