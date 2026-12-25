/// How far the brush has got with the ring.
struct InkRound: Equatable {
    /// 0 is no stroke at all, from 1.05 on the ring is closed.
    var painted: Float
    /// 0 is a loaded brush. Above, ink fills the gaps between the hairs; below, they grow until nothing is left at -1.5.
    var wetness: Float

    var isSeen: Bool { painted > 0 && wetness > -1.4 }

    func print(with ring: InkRing) -> InkLayers {
        // 1 where the brush has been, with the ragged end that its hairs leave
        let shown = ring.when.through(Self.front, times: -1, plus: painted)
        return InkLayers(
            wash: ring.cover.through(Self.bled, times: 1, plus: wetness) * shown,
            pigment: ring.cover.through(Self.dense, times: 1, plus: wetness) * shown
        )
    }

    private static let front = InkCurve(over: 0...0.0145) { ahead in ahead / 0.0145 }
    private static let dense = InkCurve(over: 0...2) { ink in InkCurve.rise(0.50, 0.66, ink) * (0.82 + 0.16 * InkCurve.rise(0.66, 1.3, ink)) }
    private static let bled = InkCurve(over: 0...1) { ink in 0.16 * InkCurve.rise(0.22, 0.5, ink) }
}
