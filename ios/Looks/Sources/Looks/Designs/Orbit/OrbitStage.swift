import SwiftUI

struct OrbitStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors
    var body: some View {
        ZStack {
            KitOrb(flight: flight, fill: colors.card.opacity(0.7), rim: colors.ink.opacity(0.4), edge: colors.card.opacity(0.5))
            KitPhaseSign(flight: flight, scale: 0.22)
        }
        .contentShape(.circle)
    }
}
