import SwiftUI

/// The flight path marker: a ring with two wings and a fin. The ring is a part of the shorter side, the rest are parts of the
/// ring's radius.
@Animatable
struct HudMarker: Shape {
    var ring: CGFloat
    var wing: CGFloat
    var fin: CGFloat
    /// 0 is level flight. In a fall, 1, the wind bends the wings up.
    var sweep: CGFloat

    /// How steep the wings are in a fall, and the rungs that rush by.
    static let slope: CGFloat = 0.32

    func path(in rect: CGRect) -> Path {
        let radius = min(rect.width, rect.height) * ring, middle = CGPoint(x: rect.midX, y: rect.midY)
        let angle = atan(Self.slope) * sweep
        return Path { path in
            path.addEllipse(in: CGRect(x: middle.x - radius, y: middle.y - radius, width: radius * 2, height: radius * 2))
            for (way, length) in [(CGVector(dx: -cos(angle), dy: -sin(angle)), wing), (CGVector(dx: cos(angle), dy: -sin(angle)), wing), (CGVector(dx: 0, dy: -1), fin)] {
                path.move(to: CGPoint(x: middle.x + way.dx * radius, y: middle.y + way.dy * radius))
                path.addLine(to: CGPoint(x: middle.x + way.dx * radius * (1 + length), y: middle.y + way.dy * radius * (1 + length)))
            }
        }
    }
}

/// Four corners that hold something, as a target is held in the sight.
@Animatable
struct HudCorners: Shape {
    var arm: CGFloat
    var cut: CGFloat
    /// How far the arms have grown towards each other: 1 is a closed frame.
    var closed: CGFloat

    func path(in rect: CGRect) -> Path {
        let wide = arm + (rect.width / 2 - arm) * closed, high = arm + (rect.height / 2 - arm) * closed
        return Path { path in
            for (x, y, right, down) in [(rect.minX, rect.minY, 1.0, 1.0), (rect.maxX, rect.minY, -1, 1), (rect.maxX, rect.maxY, -1, -1), (rect.minX, rect.maxY, 1, -1)] {
                path.addLines([
                    CGPoint(x: x + right * wide, y: y), CGPoint(x: x + right * cut, y: y),
                    CGPoint(x: x, y: y + down * cut), CGPoint(x: x, y: y + down * high),
                ])
            }
        }
    }
}

/// What a pilot sees across an instrument that has failed: four strokes from the middle to the corners.
@Animatable
struct HudCross: Shape {
    /// Where they begin, as a part of the way.
    var inner: CGFloat
    /// How far they have grown: 1 reaches the corners.
    var grown: CGFloat

    func path(in rect: CGRect) -> Path {
        let half = min(rect.width, rect.height) / 2, outer = inner + (1 - inner) * grown
        return Path { path in
            for (right, down) in [(1.0, 1.0), (-1, 1), (-1, -1), (1, -1)] {
                path.move(to: CGPoint(x: rect.midX + right * half * inner, y: rect.midY + down * half * inner))
                path.addLine(to: CGPoint(x: rect.midX + right * half * outer, y: rect.midY + down * half * outer))
            }
        }
    }
}
