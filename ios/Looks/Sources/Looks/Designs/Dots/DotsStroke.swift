import SwiftUI

/// A stroke of a sign, in dots from the middle of the field. Dots are large on it and small beside it.
enum DotsStroke {
    case line(from: SIMD2<Double>, to: SIMD2<Double>)
    /// Part of a circle, clockwise from one angle to the other. 0 is to the right.
    case bow(around: SIMD2<Double>, radius: Double, from: Angle, to: Angle)
    case spot(at: SIMD2<Double>, radius: Double)

    func distance(to dot: SIMD2<Double>) -> Double {
        switch self {
        case let .line(start, end):
            let way = end - start, offset = dot - start
            let part = min(max((offset * way).sum() / (way * way).sum(), 0), 1)
            return (offset - way * part).length
        case let .bow(middle, radius, start, end):
            let offset = dot - middle, turn = 2 * Double.pi
            let angle = atan2(offset.y, offset.x) - start.radians
            let isBeside = angle - (angle / turn).rounded(.down) * turn <= (end - start).radians
            return isBeside ? abs(offset.length - radius) : [start, end].map { (offset - SIMD2(cos($0.radians), sin($0.radians)) * radius).length }.min() ?? 0
        case let .spot(middle, radius):
            return max((dot - middle).length - radius, 0)
        }
    }
}

extension SIMD2<Double> {
    var length: Double { (self * self).sum().squareRoot() }
}
