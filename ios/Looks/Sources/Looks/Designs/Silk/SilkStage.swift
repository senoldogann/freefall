import SwiftUI

struct SilkStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        let energy = KitDraw.energy(flight)
        Canvas { context, size in
            let bands: [Color] = [
                Shade(0x34D399, opacity: 1).color,
                Shade(0xF0B429, opacity: 1).color,
                Shade(0x818CF8, opacity: 1).color,
            ]
            for (index, color) in bands.enumerated() {
                let path = KitDraw.line(steps: 96) { t in
                    let sway = sin((t * 1.6 + KitDraw.spin(flight, period: 5.2) + Double(index) * 0.22) * .pi * 2)
                    return CGPoint(x: size.width * (0.08 + t * 0.84), y: size.height * (0.28 + Double(index) * 0.16 + sway * (0.12 + energy * 0.1)))
                }
                context.stroke(path, with: .color(color.opacity(0.88)), style: StrokeStyle(lineWidth: 16 - CGFloat(index) * 3, lineCap: .round))
            }
        }
        .overlay { KitPhaseSign(flight: flight, scale: 0.14, isCleared: true) }
        .contentShape(.rect)
        .accessibilityHidden(true)
    }
}
