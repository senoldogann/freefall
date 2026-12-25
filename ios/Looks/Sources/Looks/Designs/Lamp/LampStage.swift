import SwiftUI

struct LampStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        let energy = KitDraw.energy(flight)
        Canvas { context, size in
            let filament = KitDraw.line(steps: 180) { t in
                CGPoint(x: t * size.width, y: size.height * (0.38 + sin((t * 3.2 + KitDraw.spin(flight, period: 2.8)) * .pi * 2) * 0.28 * energy))
            }
            context.stroke(filament, with: KitDraw.fading(colors.signal.opacity(0.28), over: size.width), lineWidth: 14)
            context.stroke(filament, with: KitDraw.fading(colors.signal, over: size.width), lineWidth: 3.2)
        }
        .overlay(alignment: .bottom) { KitPhaseSign(flight: flight, scale: 0.6).frame(height: 84) }
        .contentShape(.rect)
        .accessibilityHidden(true)
    }
}
