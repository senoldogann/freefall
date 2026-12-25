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
                var path = Path()
                let shift = Double(index) * 0.22
                path.move(to: CGPoint(x: size.width * 0.08, y: size.height * (0.22 + CGFloat(index) * 0.12)))
                for step in 0...40 {
                    let t = Double(step) / 40
                    let sway = sin((t * 1.6 + KitDraw.spin(flight, period: 5.2) + shift) * .pi * 2)
                    let x = size.width * (0.08 + t * 0.84)
                    let y = size.height * (0.28 + CGFloat(index) * 0.16) + sway * size.height * (0.12 + energy * 0.1)
                    path.addLine(to: CGPoint(x: x, y: y))
                }
                context.stroke(path, with: .color(color.opacity(0.88)), style: StrokeStyle(lineWidth: 16 - CGFloat(index) * 3, lineCap: .round))
            }
        }
        .overlay { KitPhaseSign(flight: flight, scale: 0.14).foregroundStyle(colors.ink) }
        .contentShape(.rect)
        .accessibilityHidden(true)
    }
}
