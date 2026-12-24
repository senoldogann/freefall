import ActivityKit
import AppIntents
import SwiftUI
import WidgetKit

@main
struct FreefallWidgets: WidgetBundle {
    var body: some Widget {
        FlightActivity()
        TalkControl()
    }
}

/// For the Control Center, the lock screen and the Action button.
struct TalkControl: ControlWidget {
    var body: some ControlWidgetConfiguration {
        StaticControlConfiguration(kind: "dev.freefall.talk") {
            ControlWidgetButton(action: TalkIntent()) {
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
            Row(state: context.state)
                .padding(16)
                .activityBackgroundTint(Color(.dial))
                .activitySystemActionForegroundColor(.white)
        } dynamicIsland: { context in
            DynamicIsland {
                DynamicIslandExpandedRegion(.bottom) { Row(state: context.state) }
            } compactLeading: {
                Badge(phase: context.state.phase)
            } compactTrailing: {
                Text(context.state.phase.title)
                    .font(.caption.weight(.semibold))
                    .lineLimit(1)
            } minimal: {
                Badge(phase: context.state.phase)
            }
            .keylineTint(Color(.signal))
        }
    }
}

private struct Badge: View {
    let phase: Phase

    var body: some View {
        Image(systemName: phase.symbol)
            .font(.caption.weight(.bold))
            .foregroundStyle(.black)
            .frame(width: 24, height: 24)
            .background(Color(.signal), in: .circle)
            .symbolEffect(.variableColor.iterative, isActive: phase == .listening)
            .accessibilityLabel(Text(phase.title))
    }
}

private struct Row: View {
    let state: FlightAttributes.ContentState

    var body: some View {
        VStack(spacing: 12) {
            line
            if state.phase == .asking { YesOrNo() }
        }
    }

    private var line: some View {
        HStack(spacing: 14) {
            Badge(phase: state.phase)
            VStack(alignment: .leading, spacing: 2) {
                Text(state.phase.title)
                    .font(.subheadline)
                    .foregroundStyle(.white.opacity(0.7))
                Text(state.text.isEmpty ? "Söyle, yapayım" : state.text)
                    .font(.headline)
                    .foregroundStyle(.white)
                    .lineLimit(state.phase == .asking ? 4 : 2)
            }
            Spacer(minLength: 0)
            if state.phase == .listening || state.phase == .working {
                Button(intent: StopIntent()) {
                    Image(systemName: "stop.fill").font(.headline)
                }
                .buttonStyle(.plain)
                .foregroundStyle(.white)
                .frame(width: 44, height: 44)
                .background(.white.opacity(0.16), in: .rect(cornerRadius: 12))
                .accessibilityLabel("Durdur")
            }
        }
    }
}

private struct YesOrNo: View {
    var body: some View {
        HStack(spacing: 10) {
            Button(intent: ConsentIntent(isGiven: false)) {
                Text("Hayır").frame(maxWidth: .infinity, minHeight: 44)
            }
            .background(.white.opacity(0.16), in: .rect(cornerRadius: 12))
            Button(intent: ConsentIntent(isGiven: true)) {
                Text("Evet").frame(maxWidth: .infinity, minHeight: 44)
            }
            .foregroundStyle(.black)
            .background(Color(.signal), in: .rect(cornerRadius: 12))
        }
        .font(.headline)
        .buttonStyle(.plain)
        .foregroundStyle(.white)
    }
}
