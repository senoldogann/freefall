import SwiftUI

/// The look in one small sign.
public struct IslandBadge: View {
    private let state: IslandState
    private let size: CGFloat
    @Environment(\.look) private var look

    public init(state: IslandState, size: CGFloat) {
        self.state = state
        self.size = size
    }

    public var body: some View { look.drawing.anyBadge(state.flight).frame(width: size, height: size).accessibilityHidden(true) }
}

/// What is going on, beside the camera.
public struct IslandMark: View {
    private let state: IslandState
    @Environment(\.look) private var look

    public init(state: IslandState) { self.state = state }

    public var body: some View {
        Group {
            // whatever the look: that it listens and what is being done is said by the same signs
            if state.phase == .listening {
                ListeningWord()
            } else {
                Group { if state.phase == .working, let doing = state.doing { DoingMark(doing: doing) } else { look.drawing.anyMark(state.flight) } }
                    .frame(width: 24, height: 24)
            }
        }
        .accessibilityElement()
        .accessibilityLabel(Text(state.phase.title))
    }
}

/// The sign of what is being done, with an arc that goes round it.
struct DoingMark: View {
    let doing: Doing

    var body: some View {
        Sign(doing.glyph)
            .typeset(\.heading)
            .fontWeight(.bold)
            .foregroundStyle(.ink)
            .contentTransition(.symbolEffect(.replace))
            .scaleEffect(0.62)
            .frame(width: 24, height: 24)
            .overlay { Arc(width: 2.5, colour: .ink) }
    }
}

/// The sign of the phase. While something is being done an arc goes round it. The strong colour is for what wants him: a question, or that it did
/// not work.
struct PhaseMark: View {
    let phase: Phase

    var body: some View {
        Sign(phase.glyph)
            .typeset(\.heading)
            .fontWeight(.bold)
            .foregroundStyle(phase == .working || phase == .landed ? .ink : .signal)
            .contentTransition(.symbolEffect(.replace))
            .scaleEffect(phase == .working ? 0.62 : 1)
            .frame(width: 24, height: 24)
            .overlay { if phase == .working { Arc(width: 2.5, colour: .ink) } }
    }
}

/// All that is left while another app is in the island, too: the look, and in the end what came of it.
public struct IslandMinimal: View {
    private let state: IslandState

    public init(state: IslandState) { self.state = state }

    public var body: some View {
        switch state.phase {
        case .landed, .failed: IslandMark(state: state)
        case .listening: ListeningDot(size: ListeningWord.height).accessibilityElement().accessibilityLabel(Text(state.phase.title))
        // iOS cuts off what is higher than 26 points (measured on an iPhone 17 Pro Max, 2026-12-25)
        case .idle, .working, .asking:
            IslandBadge(state: state, size: state.phase == .working ? 26 : 23).accessibilityElement().accessibilityLabel(Text(state.phase.title))
        }
    }
}

/// Goes round while something is being done.
struct Arc<Colour: ShapeStyle>: View {
    let width: CGFloat
    let colour: Colour

    var body: some View {
        Circle()
            .inset(by: width / 2)
            .trim(from: 0, to: 0.3)
            .stroke(colour, style: StrokeStyle(lineWidth: width, lineCap: .round))
            .turning(every: 1.1, isOn: true)
            .background { Circle().inset(by: width / 2).stroke(.quiet, lineWidth: width) }
    }
}

/// What a timer or an alarm that was put off begins with.
public struct AlarmSign: View {
    private let isTimer: Bool

    public init(isTimer: Bool) { self.isTimer = isTimer }

    public var body: some View {
        Sign(isTimer ? .timer : .snooze)
            .foregroundStyle(.signal)
            .accessibilityElement()
            .accessibilityLabel(isTimer ? localized("Sayaç") : localized("Ertelenen alarm"))
    }
}
