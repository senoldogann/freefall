import SwiftUI

struct LiquidStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors
    var body: some View {
        ZStack {
            KitRings(flight: flight, count: 4)
            KitOrb(flight: flight, fill: colors.card.opacity(0.55), rim: colors.ink.opacity(0.35))
                .padding(36)
            KitPhaseSign(flight: flight, scale: 0.18)
        }
        .contentShape(.circle)
        .scaleEffect(flight.isPressed ? 0.97 : 1)
    }
}
