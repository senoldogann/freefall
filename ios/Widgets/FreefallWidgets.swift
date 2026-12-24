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
            // without a tint of its own the lock screen shows it in glass
            Card(state: context.state)
                .padding(16)
        } dynamicIsland: { context in
            DynamicIsland {
                DynamicIslandExpandedRegion(.leading) {
                    // iOS cuts the island off at 160 points, so a question leaves less room for the dial
                    let size: CGFloat = context.state.phase == .asking ? 28 : 46
                    AltimeterFace(altitude: context.state.altitude, isDetailed: false)
                        .frame(width: size, height: size)
                        .padding(.leading, 2)
                }
                DynamicIslandExpandedRegion(.center) {
                    // a question gets all the room below, because it has to be read to the end
                    if context.state.phase != .asking {
                        Report(state: context.state).frame(maxWidth: .infinity, minHeight: 46, alignment: .leading)
                    }
                }
                DynamicIslandExpandedRegion(.trailing) {
                    if context.state.phase == .listening || context.state.phase == .working { StopButton() }
                }
                DynamicIslandExpandedRegion(.bottom) {
                    if context.state.phase == .asking {
                        VStack(alignment: .leading, spacing: 8) {
                            Text(context.state.text)
                                .font(.subheadline)
                                .lineLimit(3)
                                .fixedSize(horizontal: false, vertical: true)
                                .frame(maxWidth: .infinity, alignment: .leading)
                            YesOrNo()
                        }
                        .padding(.horizontal, 2)
                    }
                }
            } compactLeading: {
                AltimeterFace(altitude: context.state.altitude, isDetailed: false).frame(width: 24, height: 24)
            } compactTrailing: {
                Mark(phase: context.state.phase)
            } minimal: {
                AltimeterFace(altitude: context.state.altitude, isDetailed: false).frame(width: 22, height: 22)
            }
            .keylineTint(Color(.signal))
        }
    }
}

/// What is going on, in one sign.
private struct Mark: View {
    let phase: Phase

    var body: some View {
        Image(systemName: phase.symbol)
            .font(.body.weight(.bold))
            .foregroundStyle(Color(.signal))
            .contentTransition(.symbolEffect(.replace))
            .symbolEffect(.variableColor.iterative, isActive: phase == .listening)
            .accessibilityLabel(Text(phase.title))
    }
}

private struct Report: View {
    let state: FlightAttributes.ContentState

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(state.phase.title)
                .font(.subheadline)
                .foregroundStyle(.secondary)
            Text(state.text.isEmpty ? "Söyle, yapayım" : state.text)
                .font(.headline)
                .lineLimit(state.phase == .asking ? 4 : 3)
                .contentTransition(.opacity)
        }
        .accessibilityElement(children: .combine)
    }
}

private struct Card: View {
    let state: FlightAttributes.ContentState

    var body: some View {
        VStack(spacing: 12) {
            HStack(spacing: 14) {
                AltimeterFace(altitude: state.altitude, isDetailed: false).frame(width: 48, height: 48)
                Report(state: state)
                Spacer(minLength: 0)
                if state.phase == .listening || state.phase == .working { StopButton() }
            }
            if state.phase == .asking { YesOrNo() }
        }
    }
}

private struct StopButton: View {
    var body: some View {
        Button(intent: StopIntent()) {
            Image(systemName: "stop.fill")
                .font(.headline)
                .frame(width: 46, height: 46)
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .background(.fill.secondary, in: .rect(cornerRadius: 15))
        .accessibilityLabel("Durdur")
    }
}

private struct YesOrNo: View {
    var body: some View {
        HStack(spacing: 10) {
            Button(intent: ConsentIntent(isGiven: false)) {
                Text("Hayır").frame(maxWidth: .infinity, minHeight: 42).contentShape(.rect)
            }
            .background(.fill.secondary, in: .rect(cornerRadius: 15))
            Button(intent: ConsentIntent(isGiven: true)) {
                Text("Evet").frame(maxWidth: .infinity, minHeight: 42).contentShape(.rect)
            }
            .foregroundStyle(.black)
            .background(Color(.signal), in: .rect(cornerRadius: 15))
        }
        .font(.headline)
        .buttonStyle(.plain)
    }
}
