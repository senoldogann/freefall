import SwiftUI

struct StripStage: View {
    let flight: Flight
    var body: some View {
        VStack(spacing: 12) {
            KitWave(flight: flight, waves: 6).frame(height: 70)
            KitBars(flight: flight, count: 21).frame(height: 54)
        }
        .contentShape(.rect)
    }
}
