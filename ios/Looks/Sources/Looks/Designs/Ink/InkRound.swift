import Foundation

/// How far the brush has got with the ring.
struct InkRound: Equatable {
    /// 0 is no stroke at all, from 1.05 on the ring is closed.
    var painted: Float
    /// 0 is a loaded brush. Above, ink fills the gaps between the hairs; below, they grow until nothing is left at -1.5.
    var wetness: Float
    /// Runs while the brush is at work. Nil while it rests.
    var time: Double?

    var isSeen: Bool { painted > 0 && wetness > -1.4 }

    func print(on ring: InkRing) -> InkPrint {
        let shown = (70 * (painted + -1 * ring.when)).clipped(to: 0...1)
        let ink = wetness + ring.cover
        let bled = ink.through(Self.bled) * shown
        return InkPrint(pigment: ink.through(Self.dense) * shown, wash: time.map { bled.or(ahead(at: $0, on: ring)) } ?? bled)
    }

    /// Water runs on from the tip of the brush, along the way that is still to be painted.
    private func ahead(at time: Double, on ring: InkRing) -> InkPlane {
        let beat = Float(time.truncatingRemainder(dividingBy: 1.7) / 1.7), left = 1.04 - painted
        let front = painted + left * (1 - (1 - beat) * (1 - beat)), strength = 0.30 * (1 - InkCurve.rise(0.55, 1, beat)) * InkCurve.rise(0, 0.12, beat)
        let run = InkCurve(over: 0...1.1) { place in
            strength * (1 - InkCurve.rise(front - 0.05, front, place)) * InkCurve.rise(front - 0.34, front - 0.04, place)
        }
        return (0.45 + ring.cover).through(Self.damp) * ring.when.through(run)
    }

    private static let dense = InkCurve(over: -1...3) { ink in InkCurve.rise(0.50, 0.66, ink) * (0.82 + 0.16 * InkCurve.rise(0.66, 1.3, ink)) }
    private static let bled = InkCurve(over: -1...3) { ink in 0.16 * InkCurve.rise(0.22, 0.5, ink) }
    private static let damp = InkCurve(over: -1...3) { ink in InkCurve.rise(0.3, 0.6, ink) }
}
