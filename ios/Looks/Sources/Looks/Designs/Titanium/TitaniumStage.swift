import SwiftUI

struct TitaniumStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors
    var body: some View {
        ZStack {
            KitWave(flight: flight, waves: 1.8).frame(height: 80)
            KitPhaseSign(flight: flight, scale: 0.22)
                .padding(28)
                .background(colors.card.opacity(0.7), in: .circle)
        }
        .contentShape(.rect)
    }
}
