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

/// What is going on, in one sign.
public struct IslandMark: View {
    private let phase: Phase

    public init(phase: Phase) { self.phase = phase }

    public var body: some View {
        Sign(phase.glyph)
            .typeset(\.heading)
            .fontWeight(.bold)
            .foregroundStyle(.signal)
            .contentTransition(.symbolEffect(.replace))
            .symbolEffect(.pulse, isActive: phase == .listening)
            .accessibilityElement()
            .accessibilityLabel(Text(phase.title))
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
            .accessibilityLabel(isTimer ? "Sayaç" : "Ertelenen alarm")
    }
}
