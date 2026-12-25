import SwiftUI

struct MagnetStage: View {
    let flight: Flight
    @Environment(\.colors) private var colors
    var body: some View {
        ZStack {
            KitWave(flight: flight, waves: 2.4).frame(height: 70)
            KitPhaseSign(flight: flight, scale: 0.22)
                .padding(18)
                .background(colors.card, in: .circle)
        }
        .contentShape(.rect)
    }
}
