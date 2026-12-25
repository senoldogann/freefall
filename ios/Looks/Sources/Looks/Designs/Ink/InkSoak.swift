import Foundation

/// How far the drop has spread, in points of `InkPaper`. Every number may move at a pace of its own.
struct InkSoak: Equatable {
    /// Pushes the pigment out along the fibres, up to about 30. Below 0 the drop is smaller than at rest.
    var pressure: Float
    /// The same for the water that runs ahead of it.
    var water: Float
    /// 0 is wet, 1 has dried to a stain that ran down the page.
    var dryness: Float
    /// Where the ink pushes most wanders with it.
    var time: Double

    func print(on paper: InkPaper) -> InkLayers {
        let depth = depth(on: paper), force = max(pressure, 0)
        let pigment = depth.through(Self.dense, times: 1 / (3.5 + 0.5 * force), plus: 0) - paper.pool
        let halo = paper.water.through(Self.halo, times: -1, plus: water)
        let wash = halo.or(depth.through(Self.fringe, times: 1, plus: 1.6 + 0.12 * force))
        guard dryness > 0 else { return InkLayers(wash: wash, pigment: pigment) }
        let blot = blot(on: paper)
        let splashes = paper.splashes.through(Self.splash, times: -1, plus: 9 * dryness - 9)
        return InkLayers(
            wash: (dryness * paper.mottle * blot.through(Self.residue)).or((1 - dryness) * wash),
            pigment: (1 - dryness) * pigment + dryness * blot.through(Self.edge).or(splashes)
        )
    }

    /// How deep in the ink each point lies. A voice does not push the same way in all directions.
    private func depth(on paper: InkPaper) -> InkPlane {
        guard pressure > 0 else { return pressure + -1 * paper.pigment }
        let now = Float(time.truncatingRemainder(dividingBy: 1000))
        return paper.turn.through(InkCurve(over: 0...1) { turn in
            let angle = turn * 2 * .pi
            return pressure * (1 + 0.16 * sin(2 * angle + 1.7 * now) + 0.18 * sin(3 * angle - 2.3 * now + 1) + 0.14 * sin(5 * angle + 3.1 * now + 2))
        }) - paper.pigment
    }

    /// The same for a stain. It has no fingers: the water took the colour to its own edge, and some of it ran down.
    private func blot(on paper: InkPaper) -> InkPlane { (water + -1 * paper.water).or(paper.runs.depth(at: dryness)) }

    private static let dense = InkCurve(over: 0...1) { depth in 0.985 * InkCurve.rise(0.04, 1, depth) }
    /// Thin ink where the pigment ends.
    private static let fringe = InkCurve(over: 0...16) { depth in 0.15 * InkCurve.rise(0, 1.5, depth) + 0.5 * InkCurve.rise(1.5, 11, depth) }
    /// Water leaves a line where it comes to a stop.
    private static let halo = InkCurve(over: 0...8) { depth in 0.10 * InkCurve.rise(0, 1.5, depth) + 0.13 * InkCurve.rise(0, 0.9, depth) * (1 - InkCurve.rise(0.9, 4.5, depth)) }
    /// The line that dried ink leaves at its edge.
    private static let edge = InkCurve(over: 0...20) { depth in
        0.58 * InkCurve.rise(0, 1.4, depth) * (1 - InkCurve.rise(1.6, 5, depth)) + 0.06 * InkCurve.rise(0, 1, depth) * (1 - InkCurve.rise(4, 18, depth))
    }
    /// The pale middle, a little darker where the drop was, with a line wherever it paused.
    private static let residue = InkCurve(over: 0...80) { depth in
        InkCurve.rise(0, 1, depth) * (0.17 + 0.10 * InkCurve.rise(13, 24, depth) + 0.22 * line(at: 15, depth) + 0.08 * line(at: 40, depth))
    }
    private static let splash = InkCurve(over: 0...8) { depth in InkCurve.rise(0, 1.2, depth) * (0.85 - 0.30 * InkCurve.rise(2, 6, depth)) }

    private static func line(at place: Float, _ depth: Float) -> Float { InkCurve.rise(place - 5, place, depth) * (1 - InkCurve.rise(place, place + 1.6, depth)) }
}
