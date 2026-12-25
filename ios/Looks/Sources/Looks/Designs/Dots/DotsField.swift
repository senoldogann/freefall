import SwiftUI

/// Draws a picture made of dots. A place that is wider than the picture is high shows more of its columns.
struct DotsField: View, Animatable {
    var picture: DotsPicture
    /// From the middle of the outermost dots to the edge, in parts of the way from one dot to the next.
    let margin: Double
    @Environment(\.colors) private var colors

    /// Where there is no tile around the dots.
    static let closeMargin = 0.62

    nonisolated var animatableData: DotsPicture {
        get { picture }
        set { picture = newValue }
    }

    var body: some View {
        Canvas { context, area in
            guard picture.rows > 0 else { return }
            let way = min(area.width / (Double(picture.core - 1) + 2 * margin), area.height / (Double(picture.rows - 1) + 2 * margin))
            let middle = SIMD2(Double(area.width), Double(area.height)) / 2, last = middle.x / way - margin + 0.01
            // the red dot goes from one place to the next, too
            let corner = picture.place(of: 0), red = (picture.red - corner).rounded(.toNearestOrAwayFromZero) + corner
            var plate = Path(ellipseIn: Self.square(around: middle + red * way, picture.redSize * way))
            for (index, size) in picture.sizes.enumerated() where size > 0.02 {
                let place = picture.place(of: index), beside = (place - red).length - picture.redSize / 2
                guard abs(place.x) <= last else { continue }
                let square = Self.square(around: middle + place * way, size * way)
                if beside < -size / 2 - 0.1 {
                    // a hole, for which a small red dot has no room
                    if picture.redSize > 7 { plate.addEllipse(in: square) }
                } else if beside > 0.35 || picture.redSize < 0.1 {
                    // one by one, because the edges of many dots in one path come out ragged; small ones are paler
                    context.fill(Path(ellipseIn: square), with: .color(colors.ink.opacity(min(max(0.22 + (size - 0.15) * 1.95, 0.22), 1))))
                }
            }
            context.fill(plate, with: .color(colors.signal), style: FillStyle(eoFill: true))
        }
    }

    private static func square(around middle: SIMD2<Double>, _ side: Double) -> CGRect {
        CGRect(x: middle.x - side / 2, y: middle.y - side / 2, width: side, height: side)
    }
}
