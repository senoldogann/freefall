import ActivityKit
import AppIntents
import Looks
import SwiftUI
import WidgetKit

@main
struct FreefallWidgets: WidgetBundle {
    var body: some Widget {
        FlightActivity()
        AlarmActivity()
        TalkControl()
    }
}

/// For the Control Center, the lock screen and the Action button.
struct TalkControl: ControlWidget {
    var body: some ControlWidgetConfiguration {
        StaticControlConfiguration(kind: "dev.freefall.talk") {
            ControlWidgetButton(action: TalkIntent()) {
                // iOS draws controls itself and knows only its own symbols by name
                Label("Freefall'a söyle", systemImage: "arrow.down.circle")
            }
        }
        .displayName("Freefall'a söyle")
        .description("Dinler ve söylediğini yapar.")
    }
}

struct FlightActivity: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: FlightAttributes.self) { context in
            LockCard(state: context.state) { StopButton() } answers: { Answers(yes: context.state.inquiry?.yes ?? "Evet") }
                .modifier(OnLockScreen(outfit: context.state.outfit))
        } dynamicIsland: { context in
            let state = context.state
            return DynamicIsland {
                DynamicIslandExpandedRegion(.leading) { IslandLeading(state: state).onIsland(wearing: state.outfit) }
                DynamicIslandExpandedRegion(.center) { IslandCenter(state: state).onIsland(wearing: state.outfit) }
                DynamicIslandExpandedRegion(.trailing) {
                    if state.phase == .listening || state.phase == .working { StopButton().onIsland(wearing: state.outfit) }
                }
                DynamicIslandExpandedRegion(.bottom) {
                    IslandBottom(state: state) { Answers(yes: state.inquiry?.yes ?? "Evet") }.onIsland(wearing: state.outfit)
                }
            } compactLeading: {
                IslandBadge(state: state, size: 24).onIsland(wearing: state.outfit)
            } compactTrailing: {
                IslandMark(phase: state.phase).onIsland(wearing: state.outfit)
            } minimal: {
                IslandMinimal(state: state).onIsland(wearing: state.outfit)
            }
            .contentMargins(.top, 13, for: .expanded)
            .contentMargins(.bottom, 16, for: .expanded)
            .keylineTint(state.outfit.keyline)
        }
    }
}

/// A card in the fixed colours of its outfit.
struct OnLockScreen: ViewModifier {
    let outfit: Outfit
    @Environment(\.colorSchemeContrast) private var contrast

    func body(content: Content) -> some View {
        content
            .onCard(wearing: outfit)
            .activityBackgroundTint(outfit.color(\.lock, contrast))
            .activitySystemActionForegroundColor(outfit.color(\.ink, contrast))
    }
}

private struct StopButton: View {
    var body: some View {
        Button(intent: StopIntent()) { IslandButtonLabel(.stop) }
            .buttonStyle(.plain)
            .accessibilityLabel("Durdur")
    }
}

private struct Answers: View {
    let yes: String

    var body: some View {
        HStack(spacing: 10) {
            Button(intent: ConsentIntent(isGiven: false)) { IslandAnswerLabel("Vazgeç", isYes: false) }
            Button(intent: ConsentIntent(isGiven: true)) { IslandAnswerLabel(yes, isYes: true) }
        }
        .buttonStyle(.plain)
    }
}
