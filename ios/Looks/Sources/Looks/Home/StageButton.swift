import SwiftUI

/// The stage of the look is the button: one tap to talk, another one when done.
struct StageButton: View {
    let flight: Flight
    let level: @MainActor () -> Double
    let talk: () -> Void

    var body: some View {
        Button(action: talk) { EmptyView() }
            .buttonStyle(Style(flight: flight, level: level))
            .accessibilityLabel(flight.phase == .listening ? localized("Dinlemeyi bitir") : localized("Konuş"))
            .accessibilityValue(Text(flight.phase.title))
    }

    /// Draws the stage in place of a label, because only a style knows that a finger is on it.
    private struct Style: ButtonStyle {
        let flight: Flight
        let level: @MainActor () -> Double

        func makeBody(configuration: Configuration) -> some View {
            Drawn(flight: flight.with { $0.isPressed = configuration.isPressed }, level: level)
        }
    }
}

/// The stage of the look that is worn, moving with the flight.
private struct Drawn: View {
    let flight: Flight
    let level: @MainActor () -> Double
    @Environment(\.look) private var look

    var body: some View {
        Running(flight: flight, level: level, rate: look.motion.stageRate.inPhase(flight.phase)) { look.drawing.anyStage($0) }
    }
}

/// The stage alone, without being a button.
public struct StagePicture: View {
    private let flight: Flight
    private let level: Double

    public init(flight: Flight, level: Double) {
        self.flight = flight
        self.level = level
    }

    public var body: some View { Drawn(flight: flight, level: { [level] in level }) }
}
