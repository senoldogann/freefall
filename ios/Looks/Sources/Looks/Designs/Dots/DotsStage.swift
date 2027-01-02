import SwiftUI

/// The largest tile, and the display itself. It is dark in a white housing, too, as displays are, and when it comes on the
/// screen it lights up from the red dot.
struct DotsStage: View {
    let flight: Flight
    @State private var isLit = false
    @Environment(\.look) private var look
    @Environment(\.isPicture) private var isPicture
    @Environment(\.frozenTime) private var frozenTime

    var body: some View {
        // pictures and Reduce Motion begin with the display on
        let isLit = isLit || isPicture || frozenTime != nil || flight.isStill
        Falling(flight: flight, altitude: flight.altitude, isLit: isLit)
            .animation(flight.isStill ? nil : look.motion.drift, value: flight.altitude)
            .aspectRatio(1, contentMode: .fit)
            .contentShape(.rect)
            .surface(.control, in: look.corners[\.card])
            .environment(\.colorScheme, .dark)
            .onAppear { self.isLit = true }
    }
}

/// Goes down row by row, and from one phase to the next in a wave.
private struct Falling: View, Animatable {
    let flight: Flight
    var altitude: Double
    let isLit: Bool
    @Environment(\.look) private var look

    nonisolated var animatableData: Double {
        get { altitude }
        set { altitude = newValue }
    }

    var body: some View {
        DotsField(picture: isLit ? .sign(of: flight.with { $0.altitude = altitude }) : .zero, margin: 1)
            .animation(look.motion.settle, value: Cause(phase: flight.phase, isPressed: flight.isPressed, isLit: isLit))
            // with Reduce Motion no dot changes: one picture fades out and another one in
            .id(flight.isStill ? flight.phase : nil)
            .transition(.opacity)
            .accessibilityHidden(true)
    }

    /// What lets a wave run. The voice and the clock change the picture, too, but at once.
    private struct Cause: Equatable {
        let phase: Phase
        let isPressed: Bool
        let isLit: Bool
    }
}
