import SwiftUI

/// The marker in the middle, and the world around it: it banks with the voice, rushes by in a fall and comes to rest under the
/// marker when it is done.
struct HudStage: View {
    let flight: Flight
    @Environment(\.look) private var look
    @Environment(\.colors) private var colors
    @Environment(\.lettering) private var lettering
    @Environment(\.colorSchemeContrast) private var contrast

    /// How far the marker is from the upper edge. It never moves; below it there is as much world as there is room.
    static let above: CGFloat = 150
    /// Everything is drawn for a stage 300 high. A lower one is smaller, a higher one shows more.
    static func unit(_ size: CGSize) -> CGFloat { min(size.height / 300, 1) }

    private static let digits = Cut(.cockpit, .footnote, .semibold)

    var body: some View {
        GeometryReader { area in
            let unit = Self.unit(area.size), middle = CGPoint(x: area.size.width / 2, y: Self.above * unit)
            ZStack {
                HudWorld(pose: HudPose(flight, reach: area.size.height / unit - Self.above), time: flight.time, color: colors.signal, font: lettering.font(Self.digits, points: 12))
                    .animation(flight.phase == .listening ? .linear(duration: 0.2) : look.motion.settle, value: flight.level)
                    .animation(look.motion.settle, value: flight.phase)
                    .animation(look.motion.settle, value: flight.altitude)
                    .overlay { HudShadow(marker: marker, width: isInAir ? 17 : 3, unit: unit).position(middle).blendMode(.destinationOut) }
                    .compositingGroup()
                sight(unit).position(middle)
            }
            // light on glass is a little wider than its line
            .shadow(color: colors.signal.opacity(contrast == .increased ? 0 : 0.5), radius: 7)
        }
        .contentShape(.rect)
    }

    /// Then the horizon and the ladder pass behind the marker. On the ground it touches the line.
    private var isInAir: Bool { flight.phase == .idle || flight.phase == .listening }

    private var marker: HudMarker {
        let hasFailed = flight.phase == .failed
        return HudMarker(ring: HudPose.ring / 300, wing: hasFailed ? 0 : 1.55, fin: hasFailed ? 0 : 0.74, sweep: flight.phase == .working ? 1 : 0)
    }

    private func sight(_ unit: CGFloat) -> some View {
        ZStack {
            marker.stroke(.signal, lineWidth: 3 * unit)
            HudCross(inner: 0.37, grown: flight.phase == .failed ? 1 : 0)
                .stroke(.signal, lineWidth: 3 * unit)
                .padding(33 * unit)
                .opacity(flight.phase == .failed ? 1 : 0)
            HudGrip(flight: flight, unit: unit)
            Sign(flight.phase.glyph)
                .font(lettering.font(Cut(.sanFrancisco, .title2, .semibold), points: 32 * unit))
                .foregroundStyle(.signal)
                .contentTransition(.opacity)
        }
        .frame(width: 300 * unit, height: 300 * unit)
        .animation(look.motion.settle, value: flight.phase)
    }
}

/// The room that the marker takes from the world, so that nothing runs through it.
private struct HudShadow: View {
    let marker: HudMarker
    let width: CGFloat
    let unit: CGFloat

    var body: some View {
        ZStack {
            marker.stroke(style: StrokeStyle(lineWidth: width * unit, lineCap: .square))
            Circle().frame(width: 2 * HudPose.ring * unit, height: 2 * HudPose.ring * unit)
        }
        .frame(width: 300 * unit, height: 300 * unit)
    }
}

/// The corners of the sight close on the marker under the finger, and hold it while the owner has to decide.
private struct HudGrip: View {
    let flight: Flight
    let unit: CGFloat
    @Environment(\.look) private var look

    var body: some View {
        let isAsking = flight.phase == .asking, isShown = isAsking || flight.isPressed
        let open: CGFloat = isShown ? 0 : 36
        HudCorners(arm: 26 * unit, cut: 7 * unit, closed: 0)
            .stroke(.signal, lineWidth: 3 * unit)
            .frame(width: ((isAsking ? 268 : 124) + open) * unit, height: ((isAsking ? 168 : 124) + open) * unit)
            .offset(y: isAsking ? -16 * unit : 0)
            .opacity(isShown ? (isAsking && isDark ? 0.25 : 1) : 0)
            .animation(look.motion.quick, value: flight.isPressed)
    }

    /// They go out for a moment again and again until there is an answer.
    private var isDark: Bool { flight.time.truncatingRemainder(dividingBy: 1.2) > 0.85 }
}
