import SwiftUI

/// The dial on glass. The needle follows the voice, then the way down.
struct AltimeterStage: View {
    let flight: Flight
    @Environment(\.look) private var look

    var body: some View {
        AltimeterFace(altitude: needle, detail: .full)
            .animation(flight.phase == .listening ? Motion.voice : look.motion.settle, value: needle)
            .padding(10)
            .overlay { PhaseSign(flight: flight) }
            .overlay { Rim(flight: flight) }
            .contentShape(.circle)
            .surface(.control, in: .circle)
            .opacity(flight.isPressed ? 0.8 : 1)
    }

    private var needle: Double { flight.phase == .listening ? 0.04 + flight.level * 0.86 : flight.altitude }
}

/// The sign between the hub and the six, or above the hub when the needle has come to rest there.
private struct PhaseSign: View {
    let flight: Flight
    @Environment(\.lettering) private var lettering

    var body: some View {
        Fitted { side in
            Sign(flight.phase.glyph)
                .font(lettering.font(Cut(.sanFrancisco, .title2, .bold), points: side * 0.076))
                .foregroundStyle(flight.phase == .idle ? .ink : .signal)
                .contentTransition(.symbolEffect(.replace))
                .offset(y: side * (flight.phase == .failed ? -0.172 : 0.172))
        }
        .accessibilityHidden(true)
    }
}

/// The edge of the dial tells from afar what is going on: it swells with the voice, circles while something is being
/// done, and stands still in full orange when the owner has to decide.
private struct Rim: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        switch flight.phase {
        case .listening:
            Circle()
                .strokeBorder(colors.signal.opacity(0.55 + flight.level * 0.45), lineWidth: 3 + flight.level * 9)
                .animation(Motion.voice, value: flight.level)
        case .working:
            Circle()
                .inset(by: 2)
                .trim(from: 0, to: 0.28)
                .stroke(AngularGradient(colors: [colors.signal.opacity(0), colors.signal], center: .center, startAngle: .zero, endAngle: .degrees(101)), style: StrokeStyle(lineWidth: 4, lineCap: .round))
                .rotationEffect(.degrees(flight.time.truncatingRemainder(dividingBy: 1.6) / 1.6 * 360 - 90))
        case .asking:
            Circle().strokeBorder(.signal, lineWidth: 6)
        case .idle, .landed, .failed:
            EmptyView()
        }
    }
}
