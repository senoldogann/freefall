import SwiftUI

struct GlacierStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors

    var body: some View {
        Fitted { side in
            ZStack {
                ForEach(0..<8, id: \.self) { index in
                    Capsule()
                        .fill(colors.ink.opacity(0.12))
                        .frame(width: 1.2, height: side * 0.18)
                        .offset(y: -side * 0.38)
                        .rotationEffect(.degrees(Double(index) / 8 * 360 + KitDraw.spin(flight, period: 20) * 20))
                }
                KitRings(flight: flight, count: 5)
                KitPhaseSign(flight: flight, scale: 0.16)
            }
        }
        .contentShape(.rect)
    }
}
