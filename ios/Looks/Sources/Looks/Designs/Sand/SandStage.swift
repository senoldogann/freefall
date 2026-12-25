import SwiftUI

struct SandStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        Fitted { side in
            let energy = KitDraw.energy(flight)
            ZStack {
                Canvas { context, size in
                    let center = CGPoint(x: size.width / 2, y: size.height / 2)
                    let spin = KitDraw.spin(flight, period: 14) * .pi * 2
                    for ring in 0..<7 {
                        let petals = 6 + ring
                        let base = min(size.width, size.height) * (0.12 + CGFloat(ring) * 0.05 + CGFloat(energy) * 0.03)
                        for step in 0..<petals * 8 {
                            let theta = Double(step) / Double(petals * 8) * .pi * 2 + spin * (ring.isMultiple(of: 2) ? 1 : -1)
                            let radius = base * (0.78 + 0.22 * CGFloat(cos(Double(petals) * theta)))
                            let point = CGPoint(x: center.x + cos(theta) * radius, y: center.y + sin(theta) * radius)
                            let grain = CGRect(x: point.x, y: point.y, width: 2.4, height: 2.4)
                            context.fill(Path(ellipseIn: grain), with: .color(colors.signal.opacity(0.55 + energy * 0.4)))
                        }
                    }
                }
                .frame(width: side, height: side)
                KitPhaseSign(flight: flight, scale: 0.12)
            }
        }
        .contentShape(.circle)
    }
}
