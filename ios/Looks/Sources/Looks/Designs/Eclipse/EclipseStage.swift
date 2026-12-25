import SwiftUI

struct EclipseStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        Fitted { side in
            let energy = KitDraw.energy(flight)
            ZStack {
                Canvas { context, size in
                    let center = CGPoint(x: size.width / 2, y: size.height / 2)
                    let radius = min(size.width, size.height) * 0.28
                    let spin = KitDraw.spin(flight, period: 18) * .pi * 2
                    for index in 0..<56 {
                        let angle = Double(index) / 56 * .pi * 2 + spin
                        let reach = radius * (0.16 + energy * 0.28) * (0.72 + 0.28 * sin(Double(index) * 1.7))
                        var ray = Path()
                        ray.move(to: CGPoint(x: center.x + cos(angle) * radius, y: center.y + sin(angle) * radius))
                        ray.addLine(to: CGPoint(x: center.x + cos(angle) * (radius + reach), y: center.y + sin(angle) * (radius + reach)))
                        context.stroke(ray, with: .color(colors.signal.opacity(0.45 + energy * 0.35)), lineWidth: 1.3)
                    }
                }
                Circle()
                    .fill(colors.ground)
                    .frame(width: side * 0.52, height: side * 0.52)
                Circle()
                    .strokeBorder(colors.signal, lineWidth: 5 + energy * 4)
                    .frame(width: side * 0.56, height: side * 0.56)
                    .shadow(color: colors.signal.opacity(0.8), radius: 18)
                KitPhaseSign(flight: flight, scale: 0.14)
            }
        }
        .contentShape(.circle)
    }
}
