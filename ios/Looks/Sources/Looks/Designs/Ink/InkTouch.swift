import SwiftUI

/// A line of the brush through a few points, as broad at each of them as the brush is pressed there.
struct InkTouch: Shape {
    /// A place and a width as parts of the side.
    struct Point {
        let x: CGFloat
        let y: CGFloat
        let width: CGFloat

        init(_ x: CGFloat, _ y: CGFloat, _ width: CGFloat) { (self.x, self.y, self.width) = (x, y, width) }
    }

    let points: [Point]

    init(_ points: Point...) { self.points = points }

    func path(in rect: CGRect) -> Path {
        let side = min(rect.width, rect.height), origin = CGPoint(x: rect.midX - side / 2, y: rect.midY - side / 2)
        let line: [Point] = (0...(points.count - 1) * 12).map { step in at(CGFloat(step) / 12) }
        let left: [CGPoint] = line.indices.map { edge(of: line, at: $0, to: -0.5) }
        let right: [CGPoint] = line.indices.map { edge(of: line, at: $0, to: 0.5) }
        let body = Path { path in
            path.addLines(left + right.reversed())
            path.closeSubpath()
        }
        // the brush is round where it is set down and where it is lifted
        let whole = body.union(Self.end(line[0])).union(Self.end(line[line.count - 1]))
        return whole.applying(CGAffineTransform(scaleX: side, y: side)).offsetBy(dx: origin.x, dy: origin.y)
    }

    private static func end(_ point: Point) -> Path {
        Path(ellipseIn: CGRect(x: point.x - point.width / 2, y: point.y - point.width / 2, width: point.width, height: point.width))
    }

    /// The edge of the line beside one of its points.
    private func edge(of line: [Point], at index: Int, to half: CGFloat) -> CGPoint {
        let before = line[max(index - 1, 0)], after = line[min(index + 1, line.count - 1)], here = line[index]
        let across = CGVector(dx: before.y - after.y, dy: after.x - before.x), length = max(hypot(across.dx, across.dy), 0.0001)
        return CGPoint(x: here.x + across.dx / length * here.width * half, y: here.y + across.dy / length * here.width * half)
    }

    /// A smooth way through all points.
    private func at(_ place: CGFloat) -> Point {
        let index = min(Int(place), points.count - 2), part = place - CGFloat(index)
        let near = (index - 1...index + 2).map { points[min(max($0, 0), points.count - 1)] }
        let between = { (value: KeyPath<Point, CGFloat>) -> CGFloat in Self.between(near.map { $0[keyPath: value] }, part) }
        return Point(between(\.x), between(\.y), max(between(\.width), 0.004))
    }

    /// The curve of Catmull and Rom through the middle two of four values.
    private static func between(_ values: [CGFloat], _ part: CGFloat) -> CGFloat {
        let slope = values[2] - values[0]
        let bend = 2 * values[0] - 5 * values[1] + 4 * values[2] - values[3]
        let turn = 3 * values[1] - values[0] - 3 * values[2] + values[3]
        return values[1] + part / 2 * (slope + part * (bend + part * turn))
    }
}
