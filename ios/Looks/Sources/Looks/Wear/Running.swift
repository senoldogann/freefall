import SwiftUI

/// Draws a flight again and again while something is going on, and lets it rest otherwise. The only clock of the looks.
struct Running<Content: View>: View {
    let flight: Flight
    /// How loud it is right now. Asked for in every frame, because nobody announces it.
    let level: @MainActor () -> Double
    let rate: Double
    @ViewBuilder let content: (Flight) -> Content
    @Environment(\.accessibilityReduceMotion) private var isStill
    @Environment(\.frozenTime) private var frozenTime

    var body: some View {
        if let frozenTime {
            content(moment(at: frozenTime))
        } else {
            TimelineView(.animation(minimumInterval: 1 / rate, paused: isResting)) { timeline in
                content(moment(at: timeline.date.timeIntervalSinceReferenceDate))
            }
        }
    }

    /// With Reduce Motion nothing goes round, but the voice is still seen.
    private var isResting: Bool { isStill ? flight.phase != .listening : !flight.phase.isBusy }

    private func moment(at time: Double) -> Flight {
        flight.with {
            $0.isStill = isStill
            $0.time = isStill ? 0 : time
            $0.level = flight.phase == .listening ? min(max(level(), 0), 1) : 0
        }
    }
}

public extension EnvironmentValues {
    /// Stops the clock of the looks at a moment, for pictures that come out the same every time.
    @Entry var frozenTime: Double?
}
