import SwiftUI

struct SapphireStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors
    var body: some View {
        ZStack {
            KitGuilloche(flight: flight)
            Circle().fill(colors.card.opacity(0.35)).padding(70)
            KitPhaseSign(flight: flight, scale: 0.16)
        }
        .contentShape(.circle)
    }
}
