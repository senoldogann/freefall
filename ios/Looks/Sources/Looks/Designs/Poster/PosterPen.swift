import SwiftUI

/// Draws an outline from straight lines and from the three curves that the letters of the poster are made of.
struct PosterPen {
    private(set) var path = Path()
    private var place = CGPoint.zero

    /// How square a shoulder is: 0.55 is a quarter of a circle, 1 a corner.
    private static let shoulder: CGFloat = 0.68
    /// How soon a stroke bends away when it swings from one side to the other.
    private static let sway: CGFloat = 0.62

    mutating func move(_ x: CGFloat, _ y: CGFloat) {
        place = CGPoint(x: x, y: y)
        path.move(to: place)
    }

    /// Straight through all of these points.
    mutating func line(_ points: (CGFloat, CGFloat)...) {
        for (x, y) in points {
            place = CGPoint(x: x, y: y)
            path.addLine(to: place)
        }
    }

    /// Leaves upright and arrives level.
    mutating func lean(_ x: CGFloat, _ y: CGFloat) {
        curve(x, y, CGPoint(x: place.x, y: place.y + Self.shoulder * (y - place.y)), CGPoint(x: x - Self.shoulder * (x - place.x), y: y))
    }

    /// Leaves level and arrives upright.
    mutating func rise(_ x: CGFloat, _ y: CGFloat) {
        curve(x, y, CGPoint(x: place.x + Self.shoulder * (x - place.x), y: place.y), CGPoint(x: x, y: y - Self.shoulder * (y - place.y)))
    }

    /// Leaves and arrives upright.
    mutating func swing(_ x: CGFloat, _ y: CGFloat) {
        curve(x, y, CGPoint(x: place.x, y: place.y + Self.sway * (y - place.y)), CGPoint(x: x, y: y - Self.sway * (y - place.y)))
    }

    mutating func block(_ x: CGFloat, _ y: CGFloat, _ width: CGFloat, _ height: CGFloat) {
        path.addRect(CGRect(x: x, y: y, width: width, height: height))
    }

    mutating func close() { path.closeSubpath() }

    private mutating func curve(_ x: CGFloat, _ y: CGFloat, _ first: CGPoint, _ second: CGPoint) {
        place = CGPoint(x: x, y: y)
        path.addCurve(to: place, control1: first, control2: second)
    }
}
