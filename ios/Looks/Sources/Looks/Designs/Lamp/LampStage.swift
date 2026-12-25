import SwiftUI

struct LampStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        let energy = KitDraw.energy(flight)
        Canvas { context, size in
            var filament = Path()
            let mid = size.height / 2
            filament.move(to: CGPoint(x: 0, y: mid))
            for x in stride(from: 0.0, through: size.width, by: 2) {
                let t = x / size.width
                let y = mid + sin((t * 3.2 + KitDraw.spin(flight, period: 2.8)) * .pi * 2) * size.height * 0.28 * energy
                filament.addLine(to: CGPoint(x: x, y: y))
            }
            context.stroke(filament, with: .color(colors.signal.opacity(0.28)), style: StrokeStyle(lineWidth: 14, lineCap: .round))
            context.stroke(filament, with: .color(colors.signal), style: StrokeStyle(lineWidth: 3.2, lineCap: .round))
        }
        .overlay { KitPhaseSign(flight: flight, scale: 0.16).offset(y: 64) }
        .contentShape(.rect)
        .accessibilityHidden(true)
    }
}
