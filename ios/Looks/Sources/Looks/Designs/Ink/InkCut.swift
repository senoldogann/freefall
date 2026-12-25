import SwiftUI

/// A rectangle that was cut by hand: straight, but not quite. A few specks of it may have printed nothing.
struct InkCut: Shape {
    let corner: CGFloat
    let specks: Int

    func path(in rect: CGRect) -> Path {
        let short = min(rect.width, rect.height)
        var dice = InkDice(seed: 34)
        return (0..<specks).reduce(outline(in: rect, slip: min(short / 100, 1))) { shape, _ in
            let size = short * (0.012 + 0.024 * CGFloat(dice.roll()))
            // near an edge, where a stamp is pressed least
            let along = CGFloat(dice.roll()), deep = 0.02 + 0.10 * CGFloat(dice.roll()), side = Int(dice.roll() * 4)
            let part = [(along, deep), (along, 1 - deep), (deep, along), (1 - deep, along)][min(side, 3)]
            let place = CGPoint(x: rect.minX + rect.width * part.0, y: rect.minY + rect.height * part.1)
            let speck = Path(ellipseIn: CGRect(x: -size, y: -size * 0.6, width: size * 2, height: size * 1.2))
            return shape.subtracting(speck.applying(CGAffineTransform(rotationAngle: CGFloat(dice.roll()) * .pi)).offsetBy(dx: place.x, dy: place.y))
        }
    }

    /// The edge leaves the straight line by less than a point, in waves that meet again after one round.
    private func outline(in rect: CGRect, slip: CGFloat) -> Path {
        let straight = Path(roundedRect: rect.insetBy(dx: 0.6, dy: 0.6), cornerRadius: corner, style: .continuous)
        let steps = max(Int((rect.width + rect.height) / 2), 24)
        return Path { path in
            path.addLines((0..<steps).compactMap { step in
                let part = CGFloat(step) / CGFloat(steps), turn = part * 2 * .pi
                guard let point = straight.trimmedPath(from: 0, to: max(part, 0.0001)).currentPoint else { return nil }
                let wave = slip * (0.35 * sin(9 * turn + 1) + 0.3 * sin(23 * turn + 4) + 0.2 * sin(41 * turn))
                let away = atan2(point.y - rect.midY, point.x - rect.midX)
                return CGPoint(x: point.x + cos(away) * wave, y: point.y + sin(away) * wave)
            })
            path.closeSubpath()
        }
    }
}
