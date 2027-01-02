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
            let state = context.isStale ? context.state.unknown : context.state
            LockCard(state: state) { StopButton() } answers: { Answers(inquiry: state.inquiry, asker: state.asker) }
                .modifier(OnLockScreen(outfit: state.outfit))
        } dynamicIsland: { context in
            let state = context.isStale ? context.state.unknown : context.state
            return DynamicIsland {
                DynamicIslandExpandedRegion(.leading) { IslandLeading(state: state).onIsland(wearing: state.outfit) }
                DynamicIslandExpandedRegion(.center) { IslandCenter(state: state).onIsland(wearing: state.outfit) }
                DynamicIslandExpandedRegion(.trailing) { IslandTrailing(state: state) { StopButton() }.onIsland(wearing: state.outfit) }
                DynamicIslandExpandedRegion(.bottom) {
                    IslandBottom(state: state) { Answers(inquiry: state.inquiry, asker: state.asker) }.onIsland(wearing: state.outfit)
                }
            } compactLeading: {
                IslandBadge(state: state, size: 24).onIsland(wearing: state.outfit)
            } compactTrailing: {
                IslandMark(state: state).onIsland(wearing: state.outfit)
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
    let inquiry: Inquiry?
    let asker: String?

    var body: some View {
        if let inquiry {
            HStack(spacing: 10) {
                Button(intent: ConsentIntent(isGiven: false, to: inquiry.id, of: asker ?? "")) { IslandAnswerLabel(inquiry.no, isYes: false) }
                // iOS looks for his face only in the app
                if inquiry.vault == nil { Button(intent: ConsentIntent(isGiven: true, to: inquiry.id, of: asker ?? "")) { IslandAnswerLabel(inquiry.yes, isYes: true) } }
            }
            .buttonStyle(.plain)
        }
    }
}
