import SwiftUI

struct EditorialStage: View {
    let flight: Flight
    var body: some View {
        VStack(spacing: 18) {
            KitWave(flight: flight, waves: 1.4).frame(height: 36)
            KitPhaseSign(flight: flight, cut: Cut(.poster, .largeTitle, .heavy), scale: 0.34)
                .foregroundStyle(.ink)
        }
        .contentShape(.rect)
    }
}
