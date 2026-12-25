import SwiftUI

struct KineticStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        let energy = KitDraw.energy(flight)
        Canvas { context, size in
            for line in 0..<18 {
                let path = KitDraw.line(steps: 120) { t in
                    let sway = sin((t * 1.8 + Double(line) * 0.18 + KitDraw.spin(flight, period: 4.6)) * .pi * 2)
                    return CGPoint(x: t * size.width, y: size.height * (0.08 + Double(line) * 0.048 + sway * 0.07 * (0.45 + energy)))
                }
                let tint = line.isMultiple(of: 2) ? colors.signal : colors.ink.opacity(0.55)
                context.stroke(path, with: KitDraw.fading(tint.opacity(0.35 + Double(line % 3) * 0.12), over: size.width), lineWidth: 1.2)
            }
        }
        .overlay { KitPhaseSign(flight: flight, scale: 0.16, isCleared: true) }
        .contentShape(.rect)
        .accessibilityHidden(true)
    }
}
