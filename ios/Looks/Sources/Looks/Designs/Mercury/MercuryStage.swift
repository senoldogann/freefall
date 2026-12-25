import SwiftUI

struct MercuryStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors
    var body: some View {
        ZStack {
            KitOrb(flight: flight, fill: colors.signal.opacity(0.85), rim: colors.ink, edge: colors.signal.opacity(0.5))
                .padding(28)
            ForEach(0..<5, id: \.self) { index in
                Circle().fill(colors.signal.opacity(0.7))
                    .frame(width: 14, height: 14)
                    .offset(x: cos(KitDraw.spin(flight, period: 6) * .pi * 2 + Double(index)) * 110,
                            y: sin(KitDraw.spin(flight, period: 6) * .pi * 2 + Double(index) * 1.3) * 70)
            }
            KitPhaseSign(flight: flight, scale: 0.16, ink: .onSignal)
        }
        .contentShape(.circle)
    }
}
