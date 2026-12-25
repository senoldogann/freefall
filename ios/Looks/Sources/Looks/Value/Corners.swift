import SwiftUI

/// How the corners of a look are made, and how large they are by what they belong to.
public struct Corners: Hashable, Sendable {
    public enum Style: Hashable, Sendable {
        /// The even curve of iOS.
        case smooth
        /// A quarter of a circle.
        case round
        /// Cut off straight.
        case cut
    }

    public let style: Style
    public let chip: CGFloat
    public let button: CGFloat
    /// The bar at the bottom: text field, stop, yes and no.
    public let control: CGFloat
    public let card: CGFloat
    /// Buttons in the Dynamic Island and on the lock screen.
    public let island: CGFloat

    public subscript(size: KeyPath<Corners, CGFloat>) -> Plate { Plate(radius: self[keyPath: size], style: style, inset: 0) }
}

/// A rectangle with the corners of the look: `look.corners[\.card]`.
public struct Plate: InsettableShape {
    let radius: CGFloat
    let style: Corners.Style
    private(set) var inset: CGFloat

    public func path(in rect: CGRect) -> Path {
        let rect = rect.insetBy(dx: inset, dy: inset)
        let radius = min(max(radius - inset, 0), min(rect.width, rect.height) / 2)
        return switch style {
        case .smooth: Path(roundedRect: rect, cornerRadius: radius, style: .continuous)
        case .round: Path(roundedRect: rect, cornerRadius: radius, style: .circular)
        case .cut: Self.octagon(in: rect, radius)
        }
    }

    public func inset(by amount: CGFloat) -> Plate { Plate(radius: radius, style: style, inset: inset + amount) }

    private static func octagon(in rect: CGRect, _ cut: CGFloat) -> Path {
        Path { path in
            path.addLines([
                CGPoint(x: rect.minX + cut, y: rect.minY), CGPoint(x: rect.maxX - cut, y: rect.minY),
                CGPoint(x: rect.maxX, y: rect.minY + cut), CGPoint(x: rect.maxX, y: rect.maxY - cut),
                CGPoint(x: rect.maxX - cut, y: rect.maxY), CGPoint(x: rect.minX + cut, y: rect.maxY),
                CGPoint(x: rect.minX, y: rect.maxY - cut), CGPoint(x: rect.minX, y: rect.minY + cut),
            ])
            path.closeSubpath()
        }
    }
}
