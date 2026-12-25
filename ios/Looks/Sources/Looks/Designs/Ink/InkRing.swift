import Accelerate

/// One stroke of a loaded brush that goes round the drop and meets its own beginning. The brush runs dry on the way: its hairs
/// part and the tooth of the paper shows through.
struct InkRing: Sendable {
    static let side = 768

    /// How much ink the brush leaves at each point. Paper shows where it is less than a half.
    let cover: InkPlane
    /// When the brush comes by: 0 at the beginning of the stroke, 1 at its end.
    let when: InkPlane
    /// The same way in clear water.
    let track: InkPlane

    init() {
        let side = Self.side
        let place = InkPlane.polar(side: side)
        let along = (1 - Self.start + place.turn).fraction
        let slopes = InkPlane.hills(side: side, count: 16, seed: 21), tooth = InkPlane.hills(side: side, count: 300, seed: 22), bumps = InkPlane.hills(side: side, count: 110, seed: 23)
        let thirst = along.through(Self.thirst)

        // 0 in the middle of the stroke, 1 and -1 at its edges
        let aside = (place.distance - along.through(Self.path)) / along.through(Self.breadth) + 0.07 * (-0.5 + slopes) + 0.05 * thirst * (-0.5 + bumps)
        let across = (0.5 + 0.5 * aside).clipped(to: 0...1)
        let hairs = InkPlane.hairs(along: along, across: across)
        let paper = 0.75 * (-0.5 + tooth) + 0.25 * (-0.5 + InkPlane.grain(side: side))
        cover = along.through(Self.load) + 1.55 * thirst * (-0.5 + hairs) + 0.36 * thirst * paper - aside.magnitude.through(Self.edge)
        // the hairs of a brush do not end in one line
        track = cover.through(InkCurve(over: -0.15...1.6) { ink in InkCurve.rise(-0.15, 0.15, ink) * (0.17 + 0.17 * InkCurve.rise(0.4, 1.5, ink)) })
        when = along + 0.065 * (-0.5 + across.through(Self.ends)) + 0.012 * across.through(Self.bow)
    }

    /// Where the stroke begins, in turns clockwise from the top: low on the left, as a right hand would.
    static let start: Float = 0.565

    private static let path = InkCurve(over: 0...1) { place in
        0.800 + 0.012 * sin(place * 6.28 + 0.6) - 0.024 * InkCurve.rise(0.55, 1, place) + 0.005 * sin(place * 13)
    }

    /// Half as wide as the stroke is: the brush is pressed down at the beginning, eases off, and leans in once more.
    private static let breadth = InkCurve(over: 0...1) { place in
        let begin = min(max(place / 0.032, 0), 1), round = (1 - (1 - begin) * (1 - begin)).squareRoot()
        return 0.108 * (0.28 + 0.72 * round) * (1 - 0.32 * InkCurve.rise(0.03, 0.42, place) + 0.24 * InkCurve.rise(0.42, 0.74, place) - 0.34 * InkCurve.rise(0.74, 1, place))
    }

    private static let load = InkCurve(over: 0...1) { place in 1.55 - 0.35 * InkCurve.rise(0.1, 0.5, place) - 0.58 * InkCurve.rise(0.42, 0.95, place) }
    private static let thirst = InkCurve(over: 0...1) { place in 0.16 + 0.84 * InkCurve.rise(0.12, 0.85, place) }
    private static let edge = InkCurve(over: 0...2) { aside in 1.05 * pow(min(aside, 1.6), 9) }
    private static let bow = InkCurve(over: 0...1) { across in 4 * (across - 0.5) * (across - 0.5) }
    private static let ends: InkCurve = {
        var dice = InkDice(seed: 24)
        let lengths = dice.rolls(30)
        return InkCurve(over: 0...1) { across in lengths[min(Int(across * 30), 29)] }
    }()
}

private func pow(_ base: Float, _ exponent: Int) -> Float { (0..<exponent).reduce(1) { result, _ in result * base } }

private extension InkPlane {
    /// The tracks of single hairs: long along the stroke, thin across it.
    static func hairs(along: InkPlane, across: InkPlane) -> InkPlane {
        var dice = InkDice(seed: 25)
        let size = (width: 512, height: 160)
        let coarse = stretched(dice.rolls(6 * 15), (6, 15), to: size), fine = stretched(dice.rolls(13 * 48), (13, 48), to: size)
        let tracks = vDSP.linearInterpolate(coarse, fine, using: 0.5)
        let row = Float(size.height - 1) * across
        let place = Float(size.width) * (row - row.fraction) + Float(size.width - 2) * along
        return InkPlane(side: across.side, vDSP.linearInterpolate(elementsOf: tracks, using: place.values))
    }
}
