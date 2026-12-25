import SwiftUI

struct KineticStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        let energy = KitDraw.energy(flight)
        Canvas { context, size in
            for line in 0..<18 {
                var path = Path()
                let y0 = size.height * (0.08 + CGFloat(line) * 0.048)
                path.move(to: CGPoint(x: 0, y: y0))
                for x in stride(from: 0.0, through: size.width, by: 3) {
                    let t = x / size.width
                    let y = y0 + sin((t * 1.8 + Double(line) * 0.18 + KitDraw.spin(flight, period: 4.6)) * .pi * 2) * size.height * 0.07 * (0.45 + energy)
                    path.addLine(to: CGPoint(x: x, y: y))
                }
                let tint = line.isMultiple(of: 2) ? colors.signal : colors.ink.opacity(0.55)
                context.stroke(path, with: .color(tint.opacity(0.35 + Double(line % 3) * 0.12)), style: StrokeStyle(lineWidth: 1.2, lineCap: .round))
            }
        }
        .overlay { KitPhaseSign(flight: flight, scale: 0.16) }
        .contentShape(.rect)
        .accessibilityHidden(true)
    }
}
