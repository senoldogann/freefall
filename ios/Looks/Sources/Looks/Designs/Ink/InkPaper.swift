import Accelerate
import CoreGraphics

/// A sheet of wet paper with a drop on it, and how hard the drop has to press until ink gets to each point.
///
/// Ink runs fast along the fibres of paper and slowly between them. That is reckoned once, as the time a wave would need.
/// Afterwards the drop spreads and withdraws by a single number, always along the same fibres, as it would on real paper.
struct InkPaper: Sendable {
    /// Points along a side of the picture.
    static let side = 512
    /// How large the drop is at rest, as a part of the way from the middle to the edge.
    static let radius: Float = 0.56

    /// For the pigment, which only finds its way through fine channels.
    let pigment: InkPlane
    /// For the water, which runs ahead of it on all sides.
    let water: InkPlane
    /// The direction from the middle in turns, clockwise from the top.
    let turn: InkPlane
    /// How far each point is from the splashes around the drop, that only a blot has.
    let splashes: InkPlane
    /// Where dried ink is darker, around 1.
    let mottle: InkPlane
    /// How much light the middle of the drop lets through, because its pigment has moved to the edge.
    let pool: InkPlane
    /// The ways that ink takes when it runs down the page.
    let runs: InkRuns

    init() {
        let side = Self.side
        let valleys = InkPlane.hills(side: side, count: 6, seed: 11).squared, slopes = InkPlane.hills(side: side, count: 20, seed: 12), bumps = InkPlane.hills(side: side, count: 76, seed: 13)
        let grain = InkPlane.grain(side: side)
        let short = InkPlane.fibres(side: side, count: 3200, length: 8...36, width: 1.1, seed: 14)
        let long = InkPlane.fibres(side: side, count: 2200, length: 20...72, width: 1.4, seed: 15)
        let channels = InkPlane.channels(side: side, count: 260, from: Self.radius, length: 9...88, width: 2.2, seed: 16)
        let place = InkPlane.polar(side: side)

        // a drop is never quite round
        let beyond = Float(side) / 2 * (-Self.radius + place.distance) + 2.6 * (-0.5 + slopes) + 1.4 * (-0.5 + bumps)
        let tooth = 1.0 * (-0.5 + grain) + 1.6 * (-0.5 + bumps)
        let forPigment = 0.10 + 0.10 * valleys + 0.12 * slopes.squared + 0.10 * bumps + 6.5 * channels + 1.2 * short
        let forWater = 0.5 + 0.75 * valleys + 0.6 * slopes.squared + 0.35 * bumps + 3 * long + 1.5 * short + 1.2 * channels
        pigment = beyond.reached(at: forPigment) + tooth
        water = beyond.reached(at: forWater) + tooth
        turn = place.turn
        splashes = InkPlane.splashes(side: side, count: 11, from: Self.radius, seed: 17) + 5 * (-0.5 + slopes) + 2 * tooth
        mottle = 0.70 + 0.35 * bumps + 0.35 * slopes + 0.22 * grain
        pool = beyond.through(InkCurve(over: 0...160) { depth in 0.11 * InkCurve.rise(10, 130, depth) }, times: -1, plus: 0) * mottle
        runs = InkRuns(side: side, unevenness: 2.2 * (-0.5 + slopes) + 0.8 * tooth)
    }
}

/// Three lines from the drop straight down, for ink that did not stay where it was.
struct InkRuns: Sendable {
    /// How deep inside a line each point lies, and below 0 how far beside it.
    private let inside: InkPlane
    /// How far down the line at this place gets, and how far down the point is.
    private let length: InkPlane
    private let fall: InkPlane

    init(side: Int, unevenness: InkPlane) {
        let half = Float(side) / 2, (x, y) = InkPlane.ways(side: side)
        let lines: [(place: Float, half: Float, length: Float)] = [(-0.25, 7.5, 58), (0.06, 9, 104), (0.29, 6.5, 40)]
        let sway = x + y.through(InkCurve(over: -1...1) { height in 0.010 * sin(9 * height) })
        inside = sway.through(InkCurve(over: -1...1) { place in lines.map { $0.half - abs(place - $0.place) * half }.max() ?? 0 })
            // they leave the drop broadly, and only downwards
            + y.through(InkCurve(over: -1...1) { height in height < 0.2 ? -400 : 24 * exp(-max(height - 0.44, 0) * 15) }) + unevenness
        length = sway.through(InkCurve(over: -1...1) { place in lines.min { abs(place - $0.place) < abs(place - $1.place) }?.length ?? 0 })
        fall = half * (-0.52 + y)
    }

    /// How deep inside the ink each point lies when the lines have got this far, 0...1.
    func depth(at part: Float) -> InkPlane { inside - (part * length - fall).through(Self.bead) }

    /// What the round end of a line takes away from its breadth.
    private static let bead = InkCurve(over: 0...12) { rest in
        guard rest > 0 else { return 200 }
        let part = max(1 - rest / 9, 0)
        return 9 * (1 - (1 - part * part).squareRoot())
    }
}

extension InkPlane {
    /// Each point's way to the right and downwards from the middle, 1 at the edges.
    static func ways(side: Int) -> (x: InkPlane, y: InkPlane) {
        let axis = vDSP.ramp(withInitialValue: 1 / Float(side) - 1, increment: 2 / Float(side), count: side), ones = [Float](repeating: 1, count: side)
        var x = [Float](repeating: 0, count: side * side)
        // the same row again and again
        vDSP_mmul(ones, 1, axis, 1, &x, 1, vDSP_Length(side), vDSP_Length(side), 1)
        let plane = InkPlane(side: side, x)
        return (plane, plane.turned)
    }

    /// How far each point is from the middle, 1 at the edges, and in which direction, in turns clockwise from the top.
    static func polar(side: Int) -> (distance: InkPlane, turn: InkPlane) {
        let (x, y) = ways(side: side)
        let angle = InkPlane(side: side, vForce.atan2(x: (-1 * y).values, y: x.values))
        return (InkPlane(side: side, vForce.sqrt((x.squared + y.squared).values)), (1 / (2 * .pi) * angle).fraction)
    }

    /// How far each point lies beyond the edge of the nearest of a few small drops that flew off the large one.
    static func splashes(side: Int, count: Int, from radius: Float, seed: UInt64) -> InkPlane {
        var dice = InkDice(seed: seed)
        let (x, y) = ways(side: side)
        return (0..<count).reduce(InkPlane(side: side, all: 1000)) { nearest, drop in
            let angle = (Float(drop) + 0.8 * dice.roll()) / Float(count) * 2 * .pi
            let distance = radius + 0.10 + 0.24 * dice.roll(), size = 1.5 + 9 * dice.roll() * dice.roll()
            let (across, down) = (-distance * cos(angle) + x, -distance * sin(angle) + y)
            let beyond = -size + Float(side) / 2 * InkPlane(side: side, vForce.sqrt((across.squared + down.squared).values))
            return InkPlane(side: side, vDSP.minimum(nearest.values, beyond.values))
        }
    }

    /// Takes how far each point lies beyond the edge of the drop, and gives back when ink that spreads at this speed gets there.
    /// Inside the drop nothing changes.
    func reached(at speed: InkPlane) -> InkPlane {
        var cost = speed.clipped(to: 0.05...20).reciprocal
        var time = (1e6 * self).clipped(to: 0...1e5)
        // downwards and upwards, then the same across, until every detour is found
        for _ in 0..<10 {
            time = time.swept(paying: cost).turned
            cost = cost.turned
        }
        return time + clipped(to: -1e5...0)
    }

    /// Hands the shortest times on from line to line, down and up again.
    private func swept(paying cost: InkPlane) -> InkPlane {
        var time = values
        var offer = [Float](repeating: 0, count: side)
        var slant = Float(2).squareRoot()
        let count = vDSP_Length(side - 2)
        time.withUnsafeMutableBufferPointer { time in
            guard let first = time.baseAddress else { return }
            cost.values.withUnsafeBufferPointer { cost in
                guard let price = cost.baseAddress else { return }
                for (lines, back) in [(Array(1..<side), -side), (Array((0..<side - 1).reversed()), side)] {
                    for line in lines {
                        let here = first + line * side + 1, toll = price + line * side + 1
                        vDSP_vadd(here + back, 1, toll, 1, &offer, 1, count)
                        vDSP_vmin(offer, 1, here, 1, here, 1, count)
                        for step in [-1, 1] {
                            vDSP_vsma(toll, 1, &slant, here + back + step, 1, &offer, 1, count)
                            vDSP_vmin(offer, 1, here, 1, here, 1, count)
                        }
                    }
                }
            }
        }
        return InkPlane(side: side, time)
    }
}
