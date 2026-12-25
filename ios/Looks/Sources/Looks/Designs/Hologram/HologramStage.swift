import SwiftUI

struct HologramStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        Fitted { side in
            let energy = KitDraw.energy(flight)
            ZStack {
                ForEach(0..<5, id: \.self) { index in
                    Ellipse()
                        .strokeBorder(colors.signal.opacity(0.28 + Double(index) * 0.1), lineWidth: 1.4)
                        .frame(width: side * (0.42 + CGFloat(index) * 0.1), height: side * (0.26 + CGFloat(index) * 0.07))
                        .rotationEffect(.degrees(-18 + Double(index) * 4 + KitDraw.spin(flight, period: 10) * 12))
                }
                Ellipse()
                    .strokeBorder(colors.soft.opacity(0.55), lineWidth: 2)
                    .frame(width: side * 0.78, height: side * 0.46)
                    .rotationEffect(.degrees(-18))
                    .offset(x: 3, y: -2)
                Ellipse()
                    .strokeBorder(colors.signal.opacity(0.85), lineWidth: 5 + energy * 3)
                    .frame(width: side * 0.8, height: side * 0.48)
                    .rotationEffect(.degrees(-18))
                KitPhaseSign(flight: flight, scale: 0.14)
            }
        }
        .contentShape(.rect)
    }
}
