import SwiftUI

/// The outline of all the water: the ceiling, the drop, and what holds them together.
struct DropWater: Shape {
    var form: DropForm
    /// How much it trembles, and the clock for that.
    let tremble: Double
    let time: Double

    var animatableData: DropForm.Data {
        get { form.data }
        set { form.data = newValue }
    }

    func path(in rect: CGRect) -> Path { ceiling(in: rect).union(drop(in: rect)) }

    /// It reaches far above the stage, up to the edge of the screen. In the middle it runs down to the drop for as long as
    /// something holds that, ever thinner, like water does; afterwards a little hangs down.
    private func ceiling(in rect: CGRect) -> Path {
        // wider than the screen, or its rim would be seen at the sides
        let edge = rect.minY + DropForm.ceiling, middle = rect.midX, far = rect.width / 2 + 60
        let half = form.hold > 0.03 ? neck(from: edge, in: rect) : sagging(at: edge, in: rect)
        return Path { path in
            path.move(to: CGPoint(x: middle - far, y: rect.minY - 700))
            path.addLine(to: CGPoint(x: middle + far, y: rect.minY - 700))
            path.addLine(to: CGPoint(x: middle + far, y: edge))
            for curve in half { path.addCurve(to: curve.end.right(of: middle), control1: curve.first.right(of: middle), control2: curve.second.right(of: middle)) }
            path.addLine(to: CGPoint(x: middle, y: max(half[half.count - 1].end.y, rect.minY + form.y * min(form.hold * 40, 1))))
            // the same on the left, from the drop back up
            path.addLine(to: half[half.count - 1].end.left(of: middle))
            for index in half.indices.reversed() {
                let start = index == 0 ? CGPoint(x: far, y: edge) : half[index - 1].end
                path.addCurve(to: start.left(of: middle), control1: half[index].second.left(of: middle), control2: half[index].first.left(of: middle))
            }
            path.closeSubpath()
        }
    }

    /// One curve of the right half; x is measured from the middle.
    private struct Curve {
        let first: CGPoint
        let second: CGPoint
        let end: CGPoint
    }

    /// Down to a waist, and from there onto the drop in the direction of its skin, so that nobody can tell where one ends.
    private func neck(from edge: CGFloat, in rect: CGRect) -> [Curve] {
        let axes = form.axes, angle = asin(min(form.hold * 1.25, 0.96))
        let end = CGPoint(x: axes.width * sin(angle), y: rect.minY + form.y - axes.height * cos(angle))
        let height = max(end.y - edge, 1)
        let waist = CGPoint(x: end.x * 0.7, y: edge + height * 0.62)
        let along = CGPoint(x: cos(angle), y: sin(angle) * axes.height / axes.width), reach = form.radius * 0.2
        return [
            Curve(first: CGPoint(x: waist.x + form.radius * 0.95, y: edge), second: CGPoint(x: waist.x, y: waist.y - height * 0.5), end: waist),
            Curve(first: CGPoint(x: waist.x, y: waist.y + height * 0.2), second: CGPoint(x: end.x - along.x * reach, y: end.y - along.y * reach), end: end),
        ]
    }

    private func sagging(at edge: CGFloat, in rect: CGRect) -> [Curve] {
        let low = edge + 17 + 4 * sin(time * 1.3)
        return [Curve(first: CGPoint(x: rect.width * 0.2, y: edge), second: CGPoint(x: rect.width * 0.17, y: low), end: CGPoint(x: 0, y: low))]
    }

    private func drop(in rect: CGRect) -> Path {
        let centre = CGPoint(x: rect.midX, y: rect.minY + form.y)
        guard form.split > 0.01 else { return blob(at: centre, scale: 1) }
        let sides = [-1.0, 1.0].map { blob(at: CGPoint(x: centre.x + $0 * form.apart, y: centre.y), scale: form.part) }
        return sides[0].union(sides[1]).union(bridge(at: centre))
    }

    /// Water between the two halves, which gets thinner and is never quite gone.
    private func bridge(at centre: CGPoint) -> Path {
        let thin = form.radius * (0.05 + 0.75 * (1 - form.split)), thick = form.radius * 0.5, reach = form.apart * 0.72
        return Path { path in
            path.move(to: CGPoint(x: centre.x - reach, y: centre.y - thick))
            path.addQuadCurve(to: CGPoint(x: centre.x + reach, y: centre.y - thick), control: CGPoint(x: centre.x, y: centre.y + thick - 2 * thin))
            path.addLine(to: CGPoint(x: centre.x + reach, y: centre.y + thick))
            path.addQuadCurve(to: CGPoint(x: centre.x - reach, y: centre.y + thick), control: CGPoint(x: centre.x, y: centre.y - thick + 2 * thin))
            path.closeSubpath()
        }
    }

    /// Round, except for what its weight, the voice and the fall do to it.
    private func blob(at centre: CGPoint, scale: Double) -> Path {
        let axes = form.axes, count = 72
        let points = (0..<count).map { index in
            let angle = Double(index) / Double(count) * 2 * .pi
            // one slow wave for its weight and two quick ones for the voice
            let wave = 0.55 * cos(2 * angle) * sin(time * 5.1) + 0.5 * cos(3 * angle + 0.7) * sin(time * 9.3) + 0.4 * cos(5 * angle - time * 2.1) * sin(time * 14.7)
            let size = (1 + tremble * wave) * scale, up = cos(angle)
            return CGPoint(x: centre.x + sin(angle) * axes.width * size, y: centre.y - up * axes.height * size * (up < 0 ? form.belly : 1))
        }
        let middle = { (one: CGPoint, other: CGPoint) in CGPoint(x: (one.x + other.x) / 2, y: (one.y + other.y) / 2) }
        return Path { path in
            path.move(to: middle(points[count - 1], points[0]))
            for index in 0..<count { path.addQuadCurve(to: middle(points[index], points[(index + 1) % count]), control: points[index]) }
            path.closeSubpath()
        }
    }
}

private extension CGPoint {
    func right(of middle: CGFloat) -> CGPoint { CGPoint(x: middle + x, y: y) }
    func left(of middle: CGFloat) -> CGPoint { CGPoint(x: middle - x, y: y) }
}
