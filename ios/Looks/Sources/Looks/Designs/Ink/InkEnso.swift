import SwiftUI

/// The brush ring in lines, for places too small for paper and water. Its hairs lie side by side where the brush is loaded and
/// part where it runs dry. It begins low on the left and goes round clockwise.
struct InkEnso: Shape {
    /// How much of the circle is painted.
    let round: CGFloat
    /// How many hairs can be told apart.
    let hairs: Int
    /// How broad the stroke is at its beginning, as a part of the side.
    let breadth: CGFloat

    func path(in rect: CGRect) -> Path {
        let side = min(rect.width, rect.height), middle = CGPoint(x: rect.midX, y: rect.midY)
        var dice = InkDice(seed: 51)
        return Path { path in
            for hair in 0..<hairs {
                let aside = CGFloat(hair) / CGFloat(max(hairs - 1, 1)) * 2 - 1
                // the outer hairs leave the paper first
                let end = round - (0.03 + 0.09 * CGFloat(dice.roll())) * (0.4 + abs(aside)), begin = 0.012 * aside * aside
                path.addPath(ribbon(from: begin, to: end, aside: aside, in: side).offsetBy(dx: middle.x, dy: middle.y))
            }
        }
    }

    /// One hair, from its beginning to its end.
    private func ribbon(from begin: CGFloat, to end: CGFloat, aside: CGFloat, in side: CGFloat) -> Path {
        let steps = max(Int(72 * (end - begin)), 6), share = 2 / CGFloat(max(hairs - 1, 1))
        let edges = (0...steps).map { step in
            let place = begin + (end - begin) * CGFloat(step) / CGFloat(steps), part = place / max(round, 0.01)
            let half = breadth / 2 * press(part), thirst = CGFloat(InkCurve.rise(0.38, 1, Float(part)))
            let tip = min(max((end - place) / 0.07, 0), 1), root = min((place - begin) / 0.018 + 0.25, 1)
            let width = half * share * (0.78 - 0.42 * thirst) * tip.squareRoot() * root.squareRoot()
            let radius = 0.5 - breadth * 0.56 + aside * half * (1 - share * 0.35) - 0.012 * CGFloat(InkCurve.rise(0.5, 1, Float(part)))
            return (angle: (Self.start + place) * 2 * .pi, inner: radius - width, outer: radius + width)
        }
        let point = { (angle: CGFloat, radius: CGFloat) in CGPoint(x: sin(angle) * radius * side, y: -cos(angle) * radius * side) }
        return Path { path in
            path.addLines(edges.map { point($0.angle, $0.outer) } + edges.reversed().map { point($0.angle, $0.inner) })
            path.closeSubpath()
        }
    }

    /// Set down heavily, then lighter, and once more with weight before the end.
    private func press(_ part: CGFloat) -> CGFloat {
        let part = Float(part)
        return CGFloat(1 - 0.30 * InkCurve.rise(0.05, 0.42, part) + 0.18 * InkCurve.rise(0.42, 0.72, part) - 0.26 * InkCurve.rise(0.76, 1, part))
    }

    static let start: CGFloat = 0.60
}
