import SwiftUI

/// A drop that ran down the page, in lines.
struct InkRun: Shape {
    func path(in rect: CGRect) -> Path {
        let side = min(rect.width, rect.height)
        let drop = Path(ellipseIn: CGRect(x: 0.16, y: 0.02, width: 0.68, height: 0.65))
        let whole = [(x: 0.315, width: 0.105, end: 0.83), (x: 0.515, width: 0.125, end: 0.985), (x: 0.685, width: 0.095, end: 0.75)]
            .reduce(drop) { $0.union(Self.run(at: $1.x, width: $1.width, to: $1.end)) }
        return whole.applying(CGAffineTransform(scaleX: side, y: side)).offsetBy(dx: rect.midX - side / 2, dy: rect.midY - side / 2)
    }

    /// Broad where it leaves the drop, narrow on the way, and round at its end, where the ink gathers.
    private static func run(at x: CGFloat, width: CGFloat, to end: CGFloat) -> Path {
        let half = width / 2, bead = half * 1.28, top: CGFloat = 0.40, neck = end - bead * 2.6
        return Path { path in
            path.move(to: CGPoint(x: x - half * 2.4, y: top))
            path.addCurve(to: CGPoint(x: x - half * 0.92, y: neck), control1: CGPoint(x: x - half * 2.2, y: 0.60), control2: CGPoint(x: x - half * 0.92, y: 0.60))
            path.addCurve(to: CGPoint(x: x, y: end), control1: CGPoint(x: x - half * 0.92, y: neck + bead * 0.7), control2: CGPoint(x: x - bead * 1.45, y: end))
            path.addCurve(to: CGPoint(x: x + half * 0.92, y: neck), control1: CGPoint(x: x + bead * 1.45, y: end), control2: CGPoint(x: x + half * 0.92, y: neck + bead * 0.7))
            path.addCurve(to: CGPoint(x: x + half * 2.4, y: top), control1: CGPoint(x: x + half * 0.92, y: 0.60), control2: CGPoint(x: x + half * 2.2, y: 0.60))
            path.closeSubpath()
        }
    }
}
