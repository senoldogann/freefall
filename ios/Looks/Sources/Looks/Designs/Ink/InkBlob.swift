import SwiftUI

/// A drop in lines, for places too small for paper and water: never quite round, and with fingers when somebody speaks to it.
struct InkBlob: Shape {
    /// How far the longest finger reaches beyond the drop, as a part of its radius.
    let reach: CGFloat
    let fingers: Int

    func path(in rect: CGRect) -> Path {
        let radius = min(rect.width, rect.height) / 2 / (1 + reach), middle = CGPoint(x: rect.midX, y: rect.midY)
        let point = { (angle: CGFloat, distance: CGFloat) in CGPoint(x: middle.x + cos(angle) * distance, y: middle.y + sin(angle) * distance) }
        let drop = Path { path in
            path.addLines((0..<90).map { step in point(CGFloat(step) * .pi / 45, Self.edge(CGFloat(step) * .pi / 45) * radius) })
            path.closeSubpath()
        }
        var dice = InkDice(seed: 63)
        return (0..<fingers).reduce(drop) { shape, finger in
            let slot = 2 * .pi / CGFloat(fingers), angle = (CGFloat(finger) + 0.6 * CGFloat(dice.roll())) * slot
            // a voice does not push the same way in all directions
            let push = 0.62 + 0.26 * sin(2 * angle + 0.9) + 0.18 * sin(3 * angle + 2)
            let tip = Self.edge(angle) + reach * push * (0.30 + 0.70 * CGFloat(dice.roll())), lean = (CGFloat(dice.roll()) - 0.5) * slot * 2.2
            return shape.union(Path { path in
                path.move(to: point(angle - slot * 0.42, radius * 0.92))
                path.addQuadCurve(to: point(angle + lean, tip * radius), control: point(angle - slot * 0.05, radius * 1.06))
                path.addQuadCurve(to: point(angle + slot * 0.42, radius * 0.92), control: point(angle + slot * 0.05, radius * 1.06))
                path.closeSubpath()
            })
        }
    }

    private static func edge(_ angle: CGFloat) -> CGFloat { 0.985 + 0.009 * sin(2 * angle + 0.7) + 0.006 * sin(3 * angle + 2.1) + 0.004 * sin(7 * angle) }
}
