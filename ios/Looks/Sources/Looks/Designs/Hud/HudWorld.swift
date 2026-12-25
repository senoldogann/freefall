import SwiftUI

/// What lies outside: the horizon, the pitch ladder and the ground with its runway. It banks, climbs and rushes by, while the
/// marker stays where it is. The horizon is heavy and may follow the voice slowly; the rungs on it follow at once.
struct HudWorld: View, Animatable {
    var attitude: HudAttitude
    let flight: Flight
    @Environment(\.look) private var look
    @Environment(\.colors) private var colors
    @Environment(\.lettering) private var lettering

    nonisolated var animatableData: HudAttitude.AnimatableData {
        get { attitude.animatableData }
        set { attitude.animatableData = newValue }
    }

    private static let digits = Cut(.cockpit, .footnote, .semibold)

    var body: some View {
        HudCanvas(attitude: attitude, scenery: HudScenery(flight), time: flight.time, color: colors.signal, font: lettering.font(Self.digits, points: 12))
            // the first in this row that has something new decides, so a new phase does not come with the haste of the voice
            .animation(look.motion.settle, value: flight.phase)
            .animation(look.motion.settle, value: flight.altitude)
            .animation(Motion.voice, value: flight.level)
    }
}

private struct HudCanvas: View, Animatable {
    let attitude: HudAttitude
    var scenery: HudScenery
    /// Runs while something is going on.
    let time: Double
    let color: Color
    /// For the numbers of the ladder.
    let font: Font

    nonisolated var animatableData: HudScenery.AnimatableData {
        get { scenery.animatableData }
        set { scenery.animatableData = newValue }
    }

    var body: some View {
        Canvas { context, size in
            let unit = HudStage.unit(size), reach = size.height / unit - HudStage.above
            context.translateBy(x: size.width / 2, y: HudStage.above * unit)
            context.scaleBy(x: unit, y: unit)
            var world = context
            world.rotate(by: .degrees(attitude.bank))
            world.translateBy(x: 0, y: attitude.drop)
            if scenery.line > 0 { horizon(world, edge: size.width / unit * 0.62, pen: 2 / unit) }
            // on a small stage its numbers would be too small to read
            if scenery.ladder > 0 { ladder(world, reach: reach, pen: 1.6 / unit, isNumbered: unit > 0.9) }
            if scenery.speech > 0 { speech(world, reach: reach, pen: 2 / unit) }
            if scenery.rush > 0 { rush(context, reach: reach, pen: 2 / unit) }
            if scenery.runway > 0 { runway(world, length: min(reach - attitude.drop, 170) * scenery.runway, pen: 2 / unit) }
        }
    }

    private func horizon(_ context: GraphicsContext, edge: Double, pen: Double) {
        context.stroke(Path { path in
            for side in [-1.0, 1] { path.addLines([CGPoint(x: side * scenery.gap, y: 0), CGPoint(x: side * edge, y: 0)]) }
        }, with: .color(color.opacity(scenery.line)), lineWidth: pen)
    }

    /// Five degrees from rung to rung. Below the horizon they are dashed and lean towards it, as in a real one.
    private func ladder(_ context: GraphicsContext, reach: Double, pen: Double, isNumbered: Bool) {
        for step in [-5, -4, -3, -2, -1, 1, 2, 3] {
            let y = Double(-step) * 56, isBelow = step < 0
            for side in [-1.0, 1] {
                var rung = context
                rung.opacity = scenery.ladder * fade(y + attitude.drop, reach: reach)
                rung.translateBy(x: 0, y: y)
                rung.scaleBy(x: side, y: 1)
                rung.rotate(by: .degrees(isBelow ? Double(step) * 2.5 : 0))
                rung.stroke(Path { $0.addLines([CGPoint(x: 64, y: 0), CGPoint(x: 124, y: 0)]) }, with: .color(color), style: StrokeStyle(lineWidth: pen, dash: isBelow ? [16, 6] : []))
                rung.stroke(Path { $0.addLines([CGPoint(x: 124 + pen / 2, y: isBelow ? pen / 2 : -pen / 2), CGPoint(x: 124 + pen / 2, y: isBelow ? -9 : 9)]) }, with: .color(color), lineWidth: pen)
                guard isNumbered else { continue }
                rung.scaleBy(x: side, y: 1)
                rung.draw(Text(verbatim: "\(abs(step) * 5)").font(font).foregroundStyle(color), at: CGPoint(x: side * 139, y: 0))
            }
        }
    }

    /// The rungs grow with the voice, those next to the horizon most.
    private func speech(_ context: GraphicsContext, reach: Double, pen: Double) {
        for step in -15...9 where step != 0 {
            let y = Double(-step) * 56 / 3, far = Double(step * step)
            let swing = 0.62 + 0.38 * sin(Double(abs(step)) * 1.9 + time * 9.5) * cos(Double(abs(step)) * 0.8 - time * 5.1)
            let length = 12 + scenery.level * swing * 118 * exp(-far / 42)
            var rung = context
            rung.opacity = scenery.speech * (0.36 + 0.64 * min(1, scenery.level * 2.2 * exp(-far / 60))) * fade(y + attitude.drop, reach: reach)
            rung.stroke(Path { path in
                for side in [-1.0, 1] { path.addLines([CGPoint(x: side * 64, y: y), CGPoint(x: side * (64 + length), y: y)]) }
            }, with: .color(color), lineWidth: pen)
        }
    }

    /// The rungs of a fall come up from the ground and are gone past the upper edge.
    private func rush(_ context: GraphicsContext, reach: Double, pen: Double) {
        var sky = context
        sky.clip(to: Path(CGRect(x: -400, y: -HudStage.above, width: 800, height: HudStage.above + attitude.drop - 5)))
        let step = 54.0, rise = 49 * HudMarker.slope, passed = (time / 0.8).truncatingRemainder(dividingBy: 1) * step
        for beat in -3...7 {
            let y = Double(beat) * step - passed
            // the outer ends are the first to go
            sky.opacity = scenery.rush * fade(y - rise, reach: reach)
            sky.stroke(Path { path in
                for side in [-1.0, 1] { path.addLines([CGPoint(x: side * 107, y: y), CGPoint(x: side * 156, y: y - rise)]) }
            }, with: .color(color), style: StrokeStyle(lineWidth: pen, dash: [22, 7.4]))
        }
    }

    /// Seen from high up it is narrow; near the ground it opens.
    private func runway(_ context: GraphicsContext, length: Double, pen: Double) {
        let slope = 0.1 / (scenery.altitude + 0.115)
        let light = GraphicsContext.Shading.linearGradient(Gradient(colors: [color, color.opacity(0)]), startPoint: CGPoint(x: 0, y: length * 0.3), endPoint: CGPoint(x: 0, y: length))
        context.stroke(Path { path in
            for side in [-1.0, 1] { path.addLines([CGPoint(x: side * 5, y: 5), CGPoint(x: side * (5 + length * slope), y: 5 + length)]) }
            for dash in 0..<4 {
                // the nearer, the longer
                let start = 14 * pow(1.85, Double(dash))
                if start < length * 0.7 { path.addLines([CGPoint(x: 0, y: start), CGPoint(x: 0, y: min(start * 1.4, length))]) }
            }
        }, with: light, lineWidth: pen)
    }

    /// Nothing ends at an edge: the further from the marker, the darker.
    private func fade(_ y: Double, reach: Double) -> Double {
        let part = y < 0 ? -y / HudStage.above : y / reach
        return max(0, 1 - part * part)
    }
}
