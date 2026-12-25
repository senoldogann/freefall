import ActivityKit
import AlarmKit
import Looks
import SwiftUI
import WidgetKit

/// A running timer, or an alarm that was put off. It keeps the look it was set in: iOS lets nobody change it later.
struct AlarmActivity: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: AlarmAttributes<AlarmNote>.self) { context in
            let note = Self.note(of: context)
            AlarmCard(isTimer: note.isTimer) { Countdown(mode: context.state.mode) } buttons: { Controls(state: context.state) }
                .modifier(OnLockScreen(outfit: note.outfit))
        } dynamicIsland: { context in
            let note = Self.note(of: context)
            return DynamicIsland {
                DynamicIslandExpandedRegion(.leading) {
                    AlarmSign(isTimer: note.isTimer).typeset(\.sentence).padding(.leading, 6).onIsland(wearing: note.outfit)
                }
                DynamicIslandExpandedRegion(.center) {
                    Countdown(mode: context.state.mode).typeset(\.number).onIsland(wearing: note.outfit)
                }
                DynamicIslandExpandedRegion(.trailing) {
                    HStack(spacing: 8) { Controls(state: context.state) }.onIsland(wearing: note.outfit)
                }
            } compactLeading: {
                AlarmSign(isTimer: note.isTimer).typeset(\.heading).onIsland(wearing: note.outfit)
            } compactTrailing: {
                // an hour and more, or wide letters, need the room of two more digits
                Countdown(mode: context.state.mode).typeset(\.body).minimumScaleFactor(0.6).frame(maxWidth: 52).onIsland(wearing: note.outfit)
            } minimal: {
                AlarmSign(isTimer: note.isTimer).typeset(\.heading).onIsland(wearing: note.outfit)
            }
            .keylineTint(note.outfit.keyline)
        }
    }

    private static func note(of context: ActivityViewContext<AlarmAttributes<AlarmNote>>) -> AlarmNote {
        context.attributes.metadata ?? AlarmNote(isTimer: false, outfit: .first)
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
                .foregroundStyle(.soft)
        case .alert: Text("Doldu")
        @unknown default: EmptyView()
        }
    }
}

private struct Controls: View {
    let state: AlarmPresentationState

    var body: some View {
        if case .paused = state.mode {
            button(.play, "Devam et", .resume)
        } else if case .countdown = state.mode {
            button(.pause, "Duraklat", .pause)
        }
        button(.close, "Durdur", .stop)
    }

    private func button(_ glyph: Glyph, _ label: LocalizedStringKey, _ action: TimerIntent.Action) -> some View {
        Button(intent: TimerIntent(timer: state.alarmID, action: action)) { IslandButtonLabel(glyph) }
            .buttonStyle(.plain)
            .accessibilityLabel(label)
    }
}
