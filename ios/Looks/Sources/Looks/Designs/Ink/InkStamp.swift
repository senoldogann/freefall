import SwiftUI

/// The print of a stamp: colour that did not reach every point of the paper.
struct InkStamp: View {
    /// How much of the shorter side the round corners take.
    let corner: CGFloat

    var body: some View {
        Fitted { side in
            InkCut(corner: side * corner).fill(.signal).mask {
                if let print = Self.print { Image(decorative: print, scale: 3).resizable(resizingMode: .tile) }
            }
        }
    }

    private static let print: CGImage? = {
        let side = 384
        let touch = 0.5 * InkPlane.hills(side: side, count: 26, seed: 32) + 0.5 * InkPlane.hills(side: side, count: 110, seed: 33) + 0.05 * InkPlane.grain(side: side)
        let cover = touch.through(InkCurve(over: 0...1) { touch in 0.92 * InkCurve.rise(0.10, 0.19, touch) + 0.08 * InkCurve.rise(0.3, 0.6, touch) })
        return InkPrint(pigment: cover, wash: InkPlane(side: side, all: 0)).picture(in: InkTones(dense: [0, 0, 0], pale: [0, 0, 0]))
    }()
}

/// A rectangle that was cut by hand: straight, but not quite.
struct InkCut: Shape {
    let corner: CGFloat

    func path(in rect: CGRect) -> Path {
        let outline = Path(roundedRect: rect.insetBy(dx: 0.6, dy: 0.6), cornerRadius: corner, style: .continuous)
        let steps = max(Int((rect.width + rect.height) / 2), 24), size = min(min(rect.width, rect.height) / 60, 1)
        return Path { path in
            for step in 0..<steps {
                let part = CGFloat(step) / CGFloat(steps), turn = part * 2 * .pi
                guard let point = outline.trimmedPath(from: 0, to: max(part, 0.0001)).currentPoint else { continue }
                // waves that meet again after one round
                let slip = size * (0.35 * sin(9 * turn + 1) + 0.3 * sin(23 * turn + 4) + 0.2 * sin(41 * turn))
                let away = atan2(point.y - rect.midY, point.x - rect.midX)
                let place = CGPoint(x: point.x + cos(away) * slip, y: point.y + sin(away) * slip)
                if step == 0 { path.move(to: place) } else { path.addLine(to: place) }
            }
            path.closeSubpath()
        }
    }
}
