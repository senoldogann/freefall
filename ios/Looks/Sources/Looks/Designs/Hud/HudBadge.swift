import SwiftUI

/// The stage in one sign. In the small island there is room for one bold thing in each phase; from 40 points on it is the sight
/// itself, held by its corners, with the ground that comes closer.
struct HudBadge: View {
    let flight: Flight

    var body: some View {
        Fitted { side in
            if side < 40 {
                HudSign(phase: flight.phase, unit: side / 24)
            } else {
                HudSight(flight: flight, unit: side / 48)
            }
        }
    }
}

/// Drawn on a grid of 24 fields, for 23 and 26 points first: most of the time that is all there is to see of Freefall.
private struct HudSign: View {
    let phase: Phase
    let unit: CGFloat
    @Environment(\.lettering) private var lettering

    var body: some View {
        let pen = max(2.2 * unit, 2)
        ZStack {
            switch phase {
            case .idle:
                HudMarker(ring: 0.18, wing: 1.55, fin: 1.1, sweep: 0).stroke(.signal, lineWidth: pen).offset(y: 1.2 * unit)
            case .listening:
                HudMarker(ring: 0.15, wing: 1.5, fin: 0.95, sweep: 0).stroke(.signal, lineWidth: pen).offset(y: -4.4 * unit)
                HudPassing(heights: HudSpeech.strokes(7.2 * unit), step: 3.7 * unit, beat: 0.2, pen: pen).frame(width: 25 * unit, height: 8 * unit).rotationEffect(.degrees(-12)).offset(y: 5.8 * unit)
            case .working:
                HudRising(lengths: [5.6 * unit], slope: 0.36, gap: 6.4 * unit, step: 5.4 * unit, beat: 0.4, pen: pen)
                Circle().inset(by: 7.8 * unit).stroke(.signal, lineWidth: pen)
            case .asking:
                HudCorners(arm: 6.8 * unit, cut: 2.8 * unit, closed: 0).stroke(.signal, lineWidth: pen).padding(pen / 2 + 0.4 * unit)
                Sign(.question).font(lettering.font(Cut(.sanFrancisco, .footnote, .heavy), points: 13 * unit))
            case .landed:
                HudMarker(ring: 0.18, wing: 1.35, fin: 1, sweep: 0).stroke(.signal, lineWidth: pen).offset(y: -0.8 * unit)
                Rectangle().frame(width: 23 * unit, height: pen).offset(y: 8.2 * unit)
            case .failed:
                HudCross(inner: 0, grown: 1).stroke(.signal, lineWidth: 1.4 * pen).padding(2.7 * unit)
            }
        }
        .foregroundStyle(.signal)
        .frame(width: 24 * unit, height: 24 * unit)
    }
}

/// Drawn on a grid of 48 fields. Its corners are cut like those of the button on the other side of the island.
private struct HudSight: View {
    let flight: Flight
    let unit: CGFloat
    @Environment(\.look) private var look
    @Environment(\.lettering) private var lettering
    @Environment(\.colorSchemeContrast) private var contrast

    var body: some View {
        let isAsking = flight.phase == .asking, pen = 2.3 * unit
        ZStack {
            if flight.phase != .failed {
                HudCorners(arm: 14 * unit, cut: look.corners.island * unit, closed: 0)
                    .stroke(.signal, lineWidth: isAsking ? pen : 1.6 * unit)
                    .padding(1.2 * unit)
                    .opacity(isAsking || contrast == .increased ? 1 : 0.55)
            }
            switch flight.phase {
            case .idle:
                HudMarker(ring: 0.14, wing: 1.35, fin: 1, sweep: 0).stroke(.signal, lineWidth: pen).offset(y: 1.4 * unit)
            case .listening:
                HudRising(lengths: HudSpeech.strokes(11 * unit), slope: 0, gap: 9.6 * unit, step: 4.3 * unit, beat: 0.2, pen: 1.8 * unit)
                    .frame(width: 44 * unit, height: 42 * unit)
                    .rotationEffect(.degrees(-14))
                Circle().inset(by: 17.6 * unit).stroke(.signal, lineWidth: pen)
            case .working:
                fall(ground: (8.4 + 10 * flight.altitude) * unit, pen: pen)
            case .asking:
                Sign(.question).font(lettering.font(Cut(.sanFrancisco, .footnote, .heavy), points: 24 * unit))
            case .landed:
                HudMarker(ring: 0.14, wing: 1.35, fin: 0.9, sweep: 0).stroke(.signal, lineWidth: pen).offset(y: -4 * unit)
                Rectangle().frame(width: 38 * unit, height: 2 * unit).offset(y: 4.6 * unit)
                HudRunway(unit: unit).stroke(.signal, lineWidth: 1.8 * unit)
            case .failed:
                Circle().inset(by: 15.6 * unit).stroke(.signal, lineWidth: pen)
                Sign(.exclamation).font(lettering.font(Cut(.sanFrancisco, .footnote, .heavy), points: 11.5 * unit))
                HudCross(inner: 0.41, grown: 1).stroke(.signal, lineWidth: pen).padding(3 * unit)
            }
        }
        .foregroundStyle(.signal)
        .frame(width: 48 * unit, height: 48 * unit)
    }

    /// The rungs come up from the ground, which itself comes closer with every step.
    @ViewBuilder
    private func fall(ground: CGFloat, pen: CGFloat) -> some View {
        HudRising(lengths: [7.4 * unit], slope: HudMarker.slope, gap: 11.6 * unit, step: 6.2 * unit, beat: 0.4, pen: 1.8 * unit)
            .frame(width: 44 * unit, height: 36 * unit)
            .mask(alignment: .top) { Rectangle().frame(height: 18 * unit + ground) }
        HudMarker(ring: 0.13, wing: 0.55, fin: 0.8, sweep: 1).stroke(.signal, lineWidth: pen)
        Rectangle().frame(width: 38 * unit, height: 2 * unit).offset(y: ground)
    }
}

/// The two edges of the runway below the ground line of the sight.
private struct HudRunway: Shape {
    let unit: CGFloat

    func path(in rect: CGRect) -> Path {
        Path { path in
            for side in [-1.0, 1] {
                path.addLines([CGPoint(x: rect.midX + side * 1.7 * unit, y: rect.midY + 8 * unit), CGPoint(x: rect.midX + side * 8 * unit, y: rect.midY + 17 * unit)])
            }
        }
    }
}
