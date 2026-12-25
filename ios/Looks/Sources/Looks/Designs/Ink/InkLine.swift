import SwiftUI

/// One stroke of the brush from left to right, that runs dry at its end.
struct InkLine: Shape {
    func path(in rect: CGRect) -> Path {
        Path { path in
            path.addPath(Self.stroke(in: rect, from: 0, to: 0.93, at: 0) { place in
                // the brush is set down round and heavy, and gets lighter on the way
                let begin = min(place * rect.width / (rect.height * 0.45), 1), round = (1 - (1 - begin) * (1 - begin)).squareRoot()
                let press = 0.50 + 0.42 * (1 - InkCurve.rise(0.01, 0.16, Float(place))) + 0.22 * InkCurve.rise(0.42, 0.70, Float(place))
                return round * CGFloat(press * (1 - 0.8 * InkCurve.rise(0.68, 0.93, Float(place))))
            })
            // hairs that still carry ink when the others are dry
            for (from, to, at, width) in [(0.70, 1.0, -0.26, 0.20), (0.76, 0.985, 0.30, 0.16), (0.80, 0.955, 0.02, 0.22)] {
                path.addPath(Self.stroke(in: rect, from: from, to: to, at: at) { place in
                    let part = Float((place - from) / (to - from))
                    return CGFloat(width) * CGFloat(InkCurve.rise(0, 0.2, part) * (1 - InkCurve.rise(0.5, 1, part)))
                })
            }
        }
    }

    /// `width` says how much of the height the stroke takes at each place.
    private static func stroke(in rect: CGRect, from: CGFloat, to: CGFloat, at offset: CGFloat, width: (CGFloat) -> CGFloat) -> Path {
        let steps = 64
        // close together at the beginning, which is round
        let places = (0...steps).map { from + (to - from) * pow(CGFloat($0) / CGFloat(steps), 1.7) }
        let points = places.map { place in
            let sway = 0.10 * sin(place * 5.1 + 0.4) + 0.05 * sin(place * 13)
            return (x: rect.minX + rect.width * place, y: rect.midY + rect.height * (sway + offset * 0.5), half: rect.height * width(place) / 2)
        }
        return Path { path in
            path.addLines(points.map { CGPoint(x: $0.x, y: $0.y - $0.half) } + points.reversed().map { CGPoint(x: $0.x, y: $0.y + $0.half) })
            path.closeSubpath()
        }
    }
}
