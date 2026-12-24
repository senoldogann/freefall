import ActivityKit
import AlarmKit
import SwiftUI
import WidgetKit

/// A running timer, or an alarm that was put off.
struct AlarmActivity: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: AlarmAttributes<AlarmNote>.self) { context in
            HStack(spacing: 14) {
                Sign(isTimer: context.attributes.metadata?.isTimer ?? false).font(.title2)
                Countdown(mode: context.state.mode).font(.system(.largeTitle, design: .rounded, weight: .semibold))
                Spacer(minLength: 0)
                Controls(state: context.state)
            }
            .padding(16)
        } dynamicIsland: { context in
            let sign = Sign(isTimer: context.attributes.metadata?.isTimer ?? false)
            return DynamicIsland {
                DynamicIslandExpandedRegion(.leading) { sign.font(.title2).padding(.leading, 6) }
                DynamicIslandExpandedRegion(.center) {
                    Countdown(mode: context.state.mode).font(.system(.largeTitle, design: .rounded, weight: .semibold))
                }
                DynamicIslandExpandedRegion(.trailing) { Controls(state: context.state) }
            } compactLeading: {
                sign
            } compactTrailing: {
                Countdown(mode: context.state.mode).frame(maxWidth: 52)
            } minimal: {
                sign
            }
            .keylineTint(Color(.signal))
        }
    }
}

private struct Sign: View {
    let isTimer: Bool

    var body: some View {
        Image(systemName: isTimer ? "timer" : "zzz")
            .fontWeight(.bold)
            .foregroundStyle(Color(.signal))
            .accessibilityLabel(isTimer ? "Sayaç" : "Ertelenen alarm")
    }
}

private struct Countdown: View {
    let mode: AlarmPresentationState.Mode

    var body: some View {
        switch mode {
        case let .countdown(countdown):
            Text(timerInterval: min(.now, countdown.fireDate)...countdown.fireDate, countsDown: true)
                .monospacedDigit()
                .multilineTextAlignment(.trailing)
        case let .paused(paused):
            Text(Duration.seconds(paused.totalCountdownDuration - paused.previouslyElapsedDuration), format: .time(pattern: .minuteSecond))
                .monospacedDigit()
                .foregroundStyle(.secondary)
        case .alert: Text("Doldu")
        @unknown default: EmptyView()
        }
    }
}

private struct Controls: View {
    let state: AlarmPresentationState

    var body: some View {
        HStack(spacing: 8) {
            if case .paused = state.mode {
                button("play.fill", "Devam et", .resume)
            } else if case .countdown = state.mode {
                button("pause.fill", "Duraklat", .pause)
            }
            button("xmark", "Durdur", .stop)
        }
    }

    private func button(_ symbol: String, _ label: LocalizedStringKey, _ action: TimerIntent.Action) -> some View {
        Button(intent: TimerIntent(timer: state.alarmID, action: action)) {
            Image(systemName: symbol).font(.headline).frame(width: 44, height: 44).contentShape(.rect)
        }
        .buttonStyle(.plain)
        .background(.fill.secondary, in: .rect(cornerRadius: 14))
        .accessibilityLabel(label)
    }
}
